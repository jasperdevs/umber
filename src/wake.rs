//! With "Close" between paintings nothing of Umber runs. The Task Scheduler of Windows starts it when the next one is due.
use crate::settings::State;

/// Puts the next start where it belongs, or takes it away. `closed` is how the setting was before.
pub fn follow(state: &State, closed: bool) -> Result<(), String> {
    if state.closes() {
        match state.next_start(crate::engine::seconds_now()) {
            Some(when) => set(when, state.settings.interval().unwrap_or(3600)),
            None => clear(),
        }
    } else if closed {
        clear()
    } else {
        Ok(())
    }
}

/// Starts at `due`, and again after each interval in case a start was cut short.
#[cfg_attr(not(windows), allow(dead_code))]
fn task(due: &str, minutes: u64, program: &str) -> String {
    let program = program.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        "<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\
         <RegistrationInfo><Description>Hangs the next painting. Umber sets this when it closes between paintings.</Description></RegistrationInfo>\
         <Triggers><TimeTrigger><Repetition><Interval>PT{minutes}M</Interval></Repetition><StartBoundary>{due}</StartBoundary></TimeTrigger></Triggers>\
         <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\
         <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable>\
         <ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>\
         <Actions><Exec><Command>\"{program}\"</Command><Arguments>background</Arguments></Exec></Actions></Task>"
    )
}

#[cfg(windows)]
mod system {
    use windows::{
        Win32::{
            Foundation::{FILETIME, SYSTEMTIME},
            System::{
                Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx},
                TaskScheduler::{ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler},
                Time::FileTimeToSystemTime,
                Variant::VARIANT,
            },
        },
        core::BSTR,
    };

    /// Each person on the computer has their own.
    fn name() -> BSTR {
        BSTR::from(format!("Umber {}", std::env::var("USERNAME").unwrap_or_default()).trim())
    }

    fn folder() -> windows::core::Result<ITaskFolder> {
        let none = VARIANT::default();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
            service.Connect(&none, &none, &none, &none)?;
            service.GetFolder(&BSTR::from("\\"))
        }
    }

    /// Seconds since 1970 as the Task Scheduler wants them.
    pub fn written(seconds: u64) -> String {
        let ticks = (seconds + 11_644_473_600) * 10_000_000;
        let mut t = SYSTEMTIME::default();
        let _ = unsafe { FileTimeToSystemTime(&FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 }, &mut t) };
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }

    pub fn set(due: u64, every: u64) -> Result<(), String> {
        if crate::startup::is_test() {
            return Ok(());
        }
        let xml = super::task(&written(due), (every / 60).max(1), &crate::startup::program().display().to_string());
        let none = VARIANT::default();
        folder()
            .and_then(|f| unsafe { f.RegisterTask(&name(), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none) })
            .map(drop)
            .map_err(|e| format!("Windows does not take the time for the next painting: {}", e.message()))
    }

    pub fn clear() -> Result<(), String> {
        if !crate::startup::is_test() {
            // It is no trouble if there was none.
            let _ = folder().and_then(|f| unsafe { f.DeleteTask(&name(), 0) });
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use system::{clear, set};

#[cfg(not(windows))]
pub fn set(_due: u64, _every: u64) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn clear() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_with_signs_in_its_name_is_written_right() {
        let t = super::task("2026-01-02T03:04:05Z", 30, "C:\\A & B\\umber.exe");
        assert!(t.contains("\"C:\\A &amp; B\\umber.exe\"") && t.contains("PT30M"));
    }

    #[cfg(windows)]
    #[test]
    fn the_time_is_written_right() {
        assert_eq!(super::system::written(1_767_323_045), "2026-01-02T03:04:05Z");
    }
}
