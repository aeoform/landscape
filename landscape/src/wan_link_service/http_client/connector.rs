use std::io;
use std::net::IpAddr;
use std::sync::Arc;
use std::task::{Context, Poll};

use futures::future::BoxFuture;
use http::Uri;
use hyper_util::rt::TokioIo;
use socket2::SockRef;
use tokio::net::{TcpSocket, TcpStream};
use tower::Service;

use super::WanSocketBinding;

/// Resolve names without changing the original HTTP Host or TLS server name.
/// IP literals bypass the resolver. A resolver error never triggers a second
/// lookup via a different resolver.
#[async_trait::async_trait]
pub trait WanHttpResolver: Send + Sync {
    async fn resolve(&self, binding: &WanSocketBinding, host: &str) -> io::Result<Vec<IpAddr>>;
}

/// Uses the host OS resolver. Its DNS traffic is independent of the bound TCP socket.
pub struct SystemResolver;

#[async_trait::async_trait]
impl WanHttpResolver for SystemResolver {
    async fn resolve(&self, _: &WanSocketBinding, host: &str) -> io::Result<Vec<IpAddr>> {
        Ok(tokio::net::lookup_host((host, 0)).await?.map(|addr| addr.ip()).collect())
    }
}

#[derive(Clone)]
pub(super) struct WanConnector {
    pub binding: Arc<WanSocketBinding>,
    pub resolver: Arc<dyn WanHttpResolver>,
}

impl WanConnector {
    async fn connect(&self, uri: Uri) -> io::Result<TokioIo<TcpStream>> {
        let host = uri.host().ok_or(io::ErrorKind::InvalidInput)?;
        let port =
            uri.port_u16().unwrap_or(if uri.scheme_str() == Some("https") { 443 } else { 80 });
        let host = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(host);
        let addresses = match host.parse::<IpAddr>() {
            Ok(ip) => vec![ip],
            Err(_) => self.resolver.resolve(&self.binding, host).await?,
        };

        let mut last_error = None;
        for ip in addresses {
            if ip.is_ipv4() != self.binding.src.is_ipv4() {
                continue;
            }
            let socket = if ip.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
            // Only a failed remote connect can try another address. A failed
            // bind or mark must abort the entire dial, even for multi-address hosts.
            self.binding.bind(&SockRef::from(&socket))?;
            match socket.connect(self.binding.socket_addr(ip, port)).await {
                Ok(stream) => {
                    stream.set_nodelay(true)?;
                    return Ok(TokioIo::new(stream));
                }
                Err(err) => last_error = Some(err),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            io::Error::new(io::ErrorKind::AddrNotAvailable, "no address matches the WAN IP family")
        }))
    }
}

impl Service<Uri> for WanConnector {
    type Response = TokioIo<TcpStream>;
    type Error = io::Error;
    type Future = BoxFuture<'static, io::Result<Self::Response>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let connector = self.clone();
        Box::pin(async move { connector.connect(uri).await })
    }
}
