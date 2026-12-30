use crate::checks::ScanContext;
use crate::host::{wifi_link, wireless_present};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    match wifi_link(ctx.root()) {
        Some(link) if link.freq_mhz < 3000 => Finding::warn(
            "perf_wifi_band",
            "Wi-Fi associated on 2.4 GHz",
            "wlan",
            format!(
                "iface={} freq_mhz={} channel={}",
                link.iface,
                link.freq_mhz,
                link.channel
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".into())
            ),
            "Prefer a 5 GHz SSID when available. The helper does not steer Wi-Fi bands.",
            false,
            Severity::Medium,
        ),
        Some(link) if link.freq_mhz >= 5000 => Finding::pass(
            "perf_wifi_band",
            "Wi-Fi associated on 5 GHz",
            "wlan",
            format!(
                "iface={} freq_mhz={} channel={}",
                link.iface,
                link.freq_mhz,
                link.channel
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".into())
            ),
            "Stay on 5 GHz when the AP offers it. The helper does not steer Wi-Fi bands.",
            false,
        ),
        Some(link) => Finding::warn(
            "perf_wifi_band",
            "Wi-Fi frequency outside 2.4/5 GHz bands",
            "wlan",
            format!("iface={} freq_mhz={}", link.iface, link.freq_mhz),
            "Confirm the associated band. The helper does not steer Wi-Fi bands.",
            false,
            Severity::Low,
        ),
        None => {
            let evidence = if wireless_present(ctx.root()) {
                "wireless interface present but association unreadable"
            } else {
                "no wireless interface or association unreadable"
            };
            Finding::warn(
                "perf_wifi_band",
                "Wi-Fi band unreadable",
                "wlan",
                evidence,
                "Associate to a 5 GHz SSID when available. The helper does not steer Wi-Fi bands.",
                false,
                Severity::Low,
            )
        }
    }
}
