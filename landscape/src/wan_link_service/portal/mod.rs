//! One IPv4 Portal worker per enabled WAN session. Only an explicit
//! login_required response may start a login sequence.
mod step;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use landscape_common::domain::wan::link::{
    LinkStateHandle, PortalProfile, PortalRuntime, WanLinkPortalConfig, swap_if_changed,
};
use landscape_common::service::{ServiceHandle, ServiceStatus};
use tokio::time::{Instant, sleep, sleep_until, timeout};

use super::http_client::WanHttpClient;
use super::portal_profiles::PortalProfileService;
use landscape_common::database::controller::ConfigStoreController;
use step::{Failure, Variables, matches_response};
use tokio::sync::broadcast;

fn seconds(value: u16) -> Duration {
    Duration::from_secs(value.into())
}

struct Session<'a> {
    client: WanHttpClient,
    config: &'a WanLinkPortalConfig,
    profile: &'a PortalProfile,
    runtime: &'a ArcSwap<PortalRuntime>,
    vars: Variables,
    authenticated: bool,
}

impl Session<'_> {
    async fn online(&mut self, initial: bool) -> Result<bool, Failure> {
        let request = self.vars.build(&self.profile.probe.request)?;
        let response = self.client.request(request).await.map_err(|_| Failure::Retry)?;
        if matches_response(&self.profile.probe.online, &response) {
            return Ok(true);
        }
        if !matches_response(&self.profile.probe.login_required, &response) {
            return Err(Failure::Retry);
        }
        if initial {
            self.vars.extract("probe", &self.profile.probe.extract, &response)?;
        }
        Ok(false)
    }

    async fn drive(&mut self) -> Result<(), Failure> {
        swap_if_changed(self.runtime, PortalRuntime::Probing);
        if !self.online(true).await? {
            swap_if_changed(self.runtime, PortalRuntime::Authenticating);
            self.vars.set("username", self.config.credentials.username.clone());
            if let Some(password) = &self.config.credentials.password {
                self.vars.set("password", password.clone());
            }
            for step in &self.profile.login {
                self.vars.execute(&self.client, step).await?;
            }
            swap_if_changed(self.runtime, PortalRuntime::Verifying);
            if !self.online(false).await? {
                return Err(Failure::Retry);
            }
            self.authenticated = true;
        }
        swap_if_changed(self.runtime, PortalRuntime::Online);
        let period = seconds(self.config.interval_secs.unwrap_or(60));
        let mut next_probe = Instant::now() + period;
        // Never keep alive or log out a session we did not establish.
        let keepalive = self.profile.keepalive.as_ref().filter(|_| self.authenticated);
        let mut next_keepalive = keepalive.map(|k| Instant::now() + seconds(k.interval_secs));
        loop {
            tokio::select! {
                _ = sleep_until(next_probe) => {
                    match self.online(false).await {
                        Ok(true) => {
                            swap_if_changed(self.runtime, PortalRuntime::Online);
                            next_probe = Instant::now() + period;
                        }
                        Ok(false) => return Ok(()), // Fresh client and context for reauthentication.
                        Err(Failure::Retry) => {
                            swap_if_changed(self.runtime, PortalRuntime::Retry);
                            next_probe = Instant::now() + seconds(self.config.retry_interval_secs.unwrap_or(15));
                        }
                        Err(e) => return Err(e),
                    }
                }
                _ = sleep_until(next_keepalive.unwrap_or(next_probe)), if next_keepalive.is_some() => {
                    if let Some(k) = keepalive {
                        match self.vars.execute(&self.client, &k.step).await {
                            Ok(()) => {}
                            Err(Failure::InvalidConfig) => return Err(Failure::InvalidConfig),
                            Err(_) => {
                                // Keep cookies and extracted values until the probe confirms expiry.
                                swap_if_changed(self.runtime, PortalRuntime::Retry);
                                next_probe = Instant::now();
                            }
                        }
                        next_keepalive = Some(Instant::now() + seconds(k.interval_secs));
                    }
                }
            }
        }
    }
}

pub(super) async fn run(
    link: LinkStateHandle,
    chain_id: u16,
    config: WanLinkPortalConfig,
    profiles: PortalProfileService,
    status: ServiceHandle,
    runtime: Arc<ArcSwap<PortalRuntime>>,
) {
    let stop = status.stop_token();
    status.just_change_status(ServiceStatus::Running);
    let session = link.snapshot().session;
    let Some(ip) = session.v4_ip() else {
        status.just_change_status(ServiceStatus::Stop);
        return;
    };
    let active = || {
        let current = link.snapshot().session;
        current.epoch == session.epoch && current.v4_ip() == Some(ip)
    };
    while !stop.is_cancelled() && active() {
        let Some(id) = config.profile_id else {
            swap_if_changed(&runtime, PortalRuntime::InvalidConfig);
            stop.cancelled().await;
            break;
        };
        // Subscribe before reading so a concurrent commit cannot be missed.
        let mut changes = profiles.subscribe();
        let interrupted = async {
            loop {
                tokio::select! {
                    _ = stop.cancelled() => return,
                    event = changes.recv() => match event {
                        Ok(changed) if changed != id => continue,
                        // Also reload after lag to recover the current version.
                        Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => return,
                        Err(broadcast::error::RecvError::Closed) => return,
                    }
                }
            }
        };
        tokio::pin!(interrupted);
        let profile = tokio::select! {
            _ = &mut interrupted => continue,
            result = profiles.find_by_id(id) => match result {
                Ok(Some(p)) if config.validate().is_ok() && p.validate_binding(&config).is_ok() => p,
                Ok(_) => {
                    swap_if_changed(&runtime, PortalRuntime::InvalidConfig);
                    interrupted.await;
                    continue;
                }
                Err(_) => {
                    swap_if_changed(&runtime, PortalRuntime::Retry);
                    tokio::select! {
                        _ = &mut interrupted => (),
                        _ = sleep(seconds(config.retry_interval_secs.unwrap_or(15))) => (),
                    }
                    continue;
                }
            }
        };
        while !stop.is_cancelled() && active() {
            let Ok(client) = WanHttpClient::for_link_with_dns(&link, chain_id, &config.dns_servers)
            else {
                swap_if_changed(&runtime, PortalRuntime::InvalidConfig);
                interrupted.await;
                break;
            };
            let mut vars = Variables::default();
            vars.set("wan.ipv4", ip.to_string());
            if let Some(mac) = session.iface().and_then(|i| i.mac) {
                vars.set("wan.mac", mac.to_string());
            }
            let mut worker = Session {
                client: client.with_cookie_jar(),
                config: &config,
                profile: &profile,
                runtime: &runtime,
                vars,
                authenticated: false,
            };
            let result = tokio::select! {
                biased;
                _ = &mut interrupted => {
                    if worker.authenticated && active() && let Some(step) = &profile.logout {
                        let _ = timeout(Duration::from_secs(2), worker.vars.execute(&worker.client, step)).await;
                    }
                    break;
                }
                result = worker.drive() => result,
            };
            match result {
                Ok(()) => continue,
                Err(Failure::Retry) => {
                    swap_if_changed(&runtime, PortalRuntime::Retry);
                    tokio::select! {
                        _ = &mut interrupted => break,
                        _ = sleep(seconds(config.retry_interval_secs.unwrap_or(15))) => {}
                    }
                }
                Err(error) => {
                    // Keep the supervisor alive so it won't automatically retry bad credentials.
                    swap_if_changed(
                        &runtime,
                        if error == Failure::Rejected {
                            PortalRuntime::Rejected
                        } else {
                            PortalRuntime::InvalidConfig
                        },
                    );
                    interrupted.await;
                    break;
                }
            }
        }
    }
    swap_if_changed(&runtime, PortalRuntime::Stopped);
    status.just_change_status(ServiceStatus::Stop);
}
