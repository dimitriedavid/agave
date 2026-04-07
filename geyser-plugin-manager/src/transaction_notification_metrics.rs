use {
    histogram::Histogram,
    solana_clock::Slot,
    solana_metrics::datapoint_info,
    std::{collections::HashMap, sync::Mutex},
};

#[derive(Default)]
pub(crate) struct TransactionNotificationMetrics {
    slots: Mutex<HashMap<Slot, SlotTransactionNotificationMetrics>>,
}

impl TransactionNotificationMetrics {
    pub(crate) fn record(&self, slot: Slot, plugin: &str, latency_us: Option<u64>) {
        let mut slots = self.slots.lock().unwrap();
        slots.entry(slot).or_default().record(plugin, latency_us);
    }

    pub(crate) fn report_and_remove(&self, slot: Slot) {
        if let Some(slot_metrics) = self.slots.lock().unwrap().remove(&slot) {
            slot_metrics.report(slot);
        }
    }
}

#[derive(Default)]
struct SlotTransactionNotificationMetrics {
    plugins: HashMap<String, PluginTransactionNotificationMetrics>,
}

impl SlotTransactionNotificationMetrics {
    fn record(&mut self, plugin: &str, latency_us: Option<u64>) {
        self.plugins
            .entry(plugin.to_owned())
            .or_default()
            .record(latency_us);
    }

    fn report(self, slot: Slot) {
        for (plugin, stats) in self.plugins {
            stats.report(slot, plugin);
        }
    }
}

struct PluginTransactionNotificationMetrics {
    histogram: Histogram,
    total_count: u64,
    missing_first_seen_count: u64,
}

impl Default for PluginTransactionNotificationMetrics {
    fn default() -> Self {
        Self {
            histogram: Histogram::configure()
                .max_value(60_000_000)
                .build()
                .unwrap(),
            total_count: 0,
            missing_first_seen_count: 0,
        }
    }
}

impl PluginTransactionNotificationMetrics {
    fn record(&mut self, latency_us: Option<u64>) {
        self.total_count += 1;
        match latency_us {
            Some(latency_us) => {
                let _ = self.histogram.increment(latency_us);
            }
            None => self.missing_first_seen_count += 1,
        }
    }

    fn report(self, slot: Slot, plugin: String) {
        datapoint_info!(
            "geyser-plugin-tx-first-seen-to-notify",
            ("slot", slot, i64),
            ("plugin", plugin, String),
            ("count", self.total_count, i64),
            ("measured_count", self.histogram.entries(), i64),
            (
                "missing_first_seen_count",
                self.missing_first_seen_count,
                i64
            ),
            ("latency_us_min", self.histogram.minimum().unwrap_or(0), i64),
            ("latency_us_max", self.histogram.maximum().unwrap_or(0), i64),
            ("latency_us_mean", self.histogram.mean().unwrap_or(0), i64),
            (
                "latency_us_50pct",
                self.histogram.percentile(50.0).unwrap_or(0),
                i64
            ),
            (
                "latency_us_90pct",
                self.histogram.percentile(90.0).unwrap_or(0),
                i64
            ),
            (
                "latency_us_99pct",
                self.histogram.percentile(99.0).unwrap_or(0),
                i64
            )
        );
    }
}
