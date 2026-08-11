/// Integration tests for Windows Job Object — verifies automatic child process cleanup.
#[cfg(windows)]
mod job_object_tests {
    use portkit_lib::job::JobObject;
    use std::process::Command;
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    #[test]
    fn test_job_object_creation() {
        let job = JobObject::new();
        assert!(job.is_ok(), "Should create Job Object successfully: {:?}", job.err());
    }

    #[test]
    fn test_assign_process_to_job() {
        let job = JobObject::new().unwrap();

        // Start a long-running process
        let child = Command::new("cmd")
            .args(["/c", "ping -n 100 127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("Should spawn test process");

        let pid = child.id();

        // Assign to job
        let result = job.assign_process(&child);
        assert!(result.is_ok(), "Should assign process to job: {:?}", result.err());

        // Verify process is running
        assert!(is_pid_alive(pid), "Process should be running after assignment");

        // Kill it manually for cleanup
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    #[test]
    fn test_job_object_kills_children_on_drop() {
        // Spawn a process, assign to job, then drop the job — process should die
        let child = Command::new("cmd")
            .args(["/c", "ping -n 100 127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("Should spawn test process");

        let pid = child.id();

        {
            let job = JobObject::new().unwrap();
            job.assign_process(&child).unwrap();
            assert!(is_pid_alive(pid), "Process should be alive while job exists");
            // job is dropped here
        }

        // Give OS a moment to clean up
        std::thread::sleep(std::time::Duration::from_millis(500));

        // Process should be dead after job handle closed
        assert!(!is_pid_alive(pid),
            "Process (PID {}) should be killed after Job Object is dropped", pid);
    }

    #[test]
    fn test_job_object_multiple_processes() {
        let child1 = Command::new("cmd")
            .args(["/c", "ping -n 100 127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let child2 = Command::new("cmd")
            .args(["/c", "ping -n 100 127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();

        let pid1 = child1.id();
        let pid2 = child2.id();

        {
            let job = JobObject::new().unwrap();
            job.assign_process(&child1).unwrap();
            job.assign_process(&child2).unwrap();

            assert!(is_pid_alive(pid1));
            assert!(is_pid_alive(pid2));
        }

        std::thread::sleep(std::time::Duration::from_millis(500));

        assert!(!is_pid_alive(pid1), "First process should be dead after job drop");
        assert!(!is_pid_alive(pid2), "Second process should be dead after job drop");
    }

    #[test]
    fn test_job_object_does_not_kill_on_explicit_stop() {
        // If we explicitly kill the process BEFORE dropping the job, no issue
        let mut child = Command::new("cmd")
            .args(["/c", "ping -n 100 127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();

        let pid = child.id();
        let job = JobObject::new().unwrap();
        job.assign_process(&child).unwrap();

        // Explicit kill (simulates normal stop_service)
        let _ = child.kill();
        std::thread::sleep(std::time::Duration::from_millis(200));

        assert!(!is_pid_alive(pid), "Process should be dead after explicit kill");

        // Dropping job after process is already dead — should not panic
        drop(job);
    }

    /// Check if a PID is still alive
    fn is_pid_alive(pid: u32) -> bool {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {}", pid), "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        // tasklist shows the process name if alive, "INFO: No tasks" if dead
        !stdout.contains("No tasks") && !stdout.contains("INFO:") && stdout.contains(&pid.to_string())
    }
}
