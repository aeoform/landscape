export default {
  iface_cpu_balance: {
    title: "Configure NIC Soft Load Balancing",
    intro:
      "Select CPU cores for network queue processing. Choosing multiple cores can distribute load and improve performance.",
    hint_prefix: "Tip:",
    hint_suffix: 'Click "Set to 0" below to restore defaults',
    tx_title: "Transmit Queue (XPS) Core Selection",
    rx_title: "Receive Queue (RPS) Core Selection",
    set_zero: "Set to 0",
    selected: "Selected",
    none: "None",
    bitmask: "Bitmask",
    loading_cpu: "Loading CPU information...",
    reset: "Reset Selection",
    cancel: "Cancel",
    save: "Save Configuration",
  },
  iface_risk_guard: {
    title: "Confirm action on current access interface",
    warning:
      "You are currently connected through this interface. This operation may immediately disconnect this management session.",
    current_iface: "Current access interface: {iface}",
    current_ip: "Current IP: {ip}",
    current_source: "Lookup source: {source}",
    current_hostname: "Hostname: {hostname}",
    input_label: "Type interface name {iface} to confirm action",
    input_placeholder: "Enter {iface}",
    input_hint:
      "The action is only enabled when the input exactly matches the interface name.",
    confirm_button: "Confirm and continue",
  },
  route_wan: {
    title: "WAN Route Forwarding Service",
  },
  mss_clamp: {
    title: "Configure TCP MSS Clamping",
    clamp_value: "Clamp Value",
  },
  portal: {
    password_hint: "Leave blank to keep the saved password",
    title: "Portal authentication",
    username: "Username",
    password: "Password",
    dns: "Custom DNS (IPv4)",
    dns_hint:
      "Press Enter to add an address. Leave empty for WAN or system DNS.",
    steps: "Request configuration (JSON)",
    profile: "Portal profile",
    required: "Select a profile",
    interval: "Probe interval (seconds)",
    retry: "Retry interval (seconds)",
    destinations: "Login destinations",
    links: "Linked WANs",
    no_links: "None",
    import: "Import JSON",
    export: "Export JSON",
    empty: "Create or import a profile to use it on a WAN link.",
    description:
      "Profiles define probe, login, keepalive and logout requests. Set credentials and DNS on each WAN. Check for sensitive values in requests before sharing.",
    hint: "Replace the example URLs and fields. Use HTTPS and variables for credentials.",
    warning:
      "Linked WANs include {links}. Workflow changes reload authentication on linked WANs. Verify all request destinations before sending saved credentials to new addresses.",
    confirm_changes: "Confirm workflow changes",
    invalid_dns: "Enter a valid IPv4 address",
    invalid_json:
      "Enter a JSON object with probe, login and optional keepalive and logout.",
    invalid_file: "Select a profile JSON file containing a name and workflow.",
    state: {
      idle: "Waiting for IPv4",
      probing: "Probing",
      authenticating: "Signing in",
      verifying: "Verifying connectivity",
      online: "Online",
      retry: "Waiting to retry",
      rejected: "Login rejected, paused",
      invalid_config: "Invalid configuration",
      stopped: "Stopped",
    },
  },
  health_check: {
    title: "WAN Link Health Check",
    targets: "Probe Targets (IPv4 / IPv6)",
    targets_tooltip:
      "Up to 4 IPv4 or IPv6 targets. With gateway probing enabled, the gateway learned by the session is probed additionally each round.",
    target_placeholder: "e.g. 1.1.1.1",
    add_target: "Add Probe Target",
    probe_gateway: "Probe Default Gateway",
    probe_gateway_hint:
      "Additionally probe the gateway learned from the session (DHCP/PPPoE).",
    interval_secs: "Interval (s)",
    interval_tooltip:
      "Time between probe rounds. Range 1-65535 seconds, default 10.",
    timeout_ms: "Timeout (ms)",
    timeout_tooltip:
      "How long a single probe waits for a reply. Range 1-10000 ms, default 1000; must be shorter than the interval.",
    failure_threshold: "Failure Threshold",
    failure_threshold_tooltip:
      "Consecutive failed rounds before the link is marked unhealthy. Range 1-100, default 3.",
    recovery_threshold: "Recovery Threshold",
    recovery_threshold_tooltip:
      "Consecutive successful rounds required to mark an unhealthy link healthy again. Range 1-100, default 3; keep it no smaller than the failure threshold to avoid flapping.",
    reliability: "Min Targets Up per Round",
    reliability_tooltip:
      "IPv4 and IPv6 are evaluated separately. If a family has fewer targets than the threshold, every probeable target in that family must respond.",
    reliability_range: "Reliability must be between 1 and 100",
    invalid_target: "Probe targets must be valid IPv4 or IPv6 addresses",
    nothing_to_probe:
      "Nothing to probe: add at least one target or enable gateway probing",
    save_failed: "Save failed",
  },
};
