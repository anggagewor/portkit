//! Windows Job Object management.
//!
//! Creates a Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
//! When all handles to the Job Object are closed (including when the Portkit process
//! dies unexpectedly), Windows kernel automatically terminates all child processes
//! assigned to the job. This eliminates orphan processes completely.

use std::process::Child;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::OpenProcess;
use windows_sys::Win32::System::Threading::PROCESS_ALL_ACCESS;

/// Wrapper around a Windows Job Object handle.
/// When this struct is dropped, the handle is closed, which triggers
/// automatic termination of all assigned processes (if KILL_ON_JOB_CLOSE is set).
pub struct JobObject {
    handle: HANDLE,
}

// SAFETY: The HANDLE is only used via Win32 API calls which are thread-safe.
unsafe impl Send for JobObject {}
unsafe impl Sync for JobObject {}

impl JobObject {
    /// Create a new Job Object with KILL_ON_JOB_CLOSE enabled.
    /// All child processes assigned to this job will be automatically killed
    /// when the last handle to the job is closed (i.e., when Portkit exits or crashes).
    pub fn new() -> Result<Self, String> {
        unsafe {
            // Create unnamed job object
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return Err(format!(
                    "Failed to create Job Object (error: {})",
                    std::io::Error::last_os_error()
                ));
            }

            // Configure: kill all processes when job handle is closed
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let success = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );

            if success == 0 {
                let err = std::io::Error::last_os_error();
                CloseHandle(handle);
                return Err(format!("Failed to configure Job Object: {}", err));
            }

            Ok(Self { handle })
        }
    }

    /// Assign a child process to this Job Object.
    /// Once assigned, the process will be automatically killed when the job is closed.
    pub fn assign_process(&self, child: &Child) -> Result<(), String> {
        let pid = child.id();
        unsafe {
            // Open process handle with required access
            let process_handle = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
            if process_handle.is_null() || process_handle == INVALID_HANDLE_VALUE {
                return Err(format!(
                    "Failed to open process {} for job assignment (error: {})",
                    pid,
                    std::io::Error::last_os_error()
                ));
            }

            let success = AssignProcessToJobObject(self.handle, process_handle);
            CloseHandle(process_handle);

            if success == 0 {
                // Non-fatal: process may already be in a job (nested jobs supported since Win8+)
                let err = std::io::Error::last_os_error();
                log::warn!("Failed to assign PID {} to job object: {} (non-fatal)", pid, err);
            }
        }
        Ok(())
    }
}

impl Drop for JobObject {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}
