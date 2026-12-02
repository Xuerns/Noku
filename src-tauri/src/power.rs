use serde::Serialize;

const LOW_BATTERY_THRESHOLD_PERCENT: u8 = 20;
const AC_LINE_OFFLINE: u8 = 0;
const BATTERY_FLAG_NO_BATTERY: u8 = 128;
const POWER_VALUE_UNKNOWN: u8 = 255;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerStatus {
    pub has_battery: bool,
    pub on_battery: bool,
    pub percent: Option<u8>,
    pub is_low: bool,
}

fn parse_power_status(
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
) -> PowerStatus {
    if battery_flag == POWER_VALUE_UNKNOWN || (battery_flag & BATTERY_FLAG_NO_BATTERY) != 0 {
        return PowerStatus::default();
    }

    let percent = if battery_life_percent <= 100 {
        Some(battery_life_percent)
    } else {
        None
    };

    let on_battery = ac_line_status == AC_LINE_OFFLINE;
    let is_low = on_battery && percent.is_some_and(|pct| pct <= LOW_BATTERY_THRESHOLD_PERCENT);

    PowerStatus {
        has_battery: true,
        on_battery,
        percent,
        is_low,
    }
}

#[cfg(target_os = "windows")]
fn read_system_power_status() -> PowerStatus {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut status = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
    if !ok {
        return PowerStatus::default();
    }

    parse_power_status(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}

#[cfg(not(target_os = "windows"))]
fn read_system_power_status() -> PowerStatus {
    PowerStatus::default()
}

#[tauri::command]
pub fn get_power_status() -> PowerStatus {
    read_system_power_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_without_battery_is_never_low() {
        let status = parse_power_status(1, BATTERY_FLAG_NO_BATTERY, POWER_VALUE_UNKNOWN);
        assert_eq!(status, PowerStatus::default());
    }

    #[test]
    fn charging_low_battery_is_not_marked_low() {
        let status = parse_power_status(1, 8, 12);
        assert!(status.has_battery);
        assert!(!status.on_battery);
        assert_eq!(status.percent, Some(12));
        assert!(!status.is_low);
    }

    #[test]
    fn unplugged_above_threshold_is_not_low() {
        let status = parse_power_status(0, 1, 21);
        assert!(status.has_battery);
        assert!(status.on_battery);
        assert_eq!(status.percent, Some(21));
        assert!(!status.is_low);
    }

    #[test]
    fn unplugged_at_or_below_threshold_is_low() {
        let at_twenty = parse_power_status(0, 2, 20);
        assert!(at_twenty.is_low);
        assert_eq!(at_twenty.percent, Some(20));

        let critical = parse_power_status(0, 4, 7);
        assert!(critical.is_low);
        assert_eq!(critical.percent, Some(7));
    }

    #[test]
    fn unknown_percent_is_handled_safely() {
        let status = parse_power_status(0, 1, POWER_VALUE_UNKNOWN);
        assert!(status.has_battery);
        assert!(status.on_battery);
        assert_eq!(status.percent, None);
        assert!(!status.is_low);
    }
}
