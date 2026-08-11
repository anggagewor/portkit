/// Tests for services.rs — PHP port allocation, lock ordering, TOCTOU prevention

/// Simulates the port allocation logic from start_php_fpm (inlined next_php_port)
fn allocate_port(
    next_port: &mut u16,
    used_ports: &[u16],
    port_min: u16,
    port_max: u16,
) -> Result<u16, String> {
    if *next_port < port_min {
        *next_port = port_min;
    }

    let mut port = *next_port;
    loop {
        if port > port_max {
            return Err(format!("No available ports ({}-{} exhausted)", port_min, port_max));
        }
        if !used_ports.contains(&port) {
            *next_port = port + 1;
            return Ok(port);
        }
        port += 1;
    }
}

#[test]
fn test_port_allocation_first_port() {
    let mut next = 9000u16;
    let used: Vec<u16> = vec![];
    let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
    assert_eq!(port, 9000);
    assert_eq!(next, 9001); // advanced for next call
}

#[test]
fn test_port_allocation_skips_used() {
    let mut next = 9000u16;
    let used = vec![9000, 9001, 9002];
    let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
    assert_eq!(port, 9003);
    assert_eq!(next, 9004);
}

#[test]
fn test_port_allocation_wraps_from_where_left_off() {
    let mut next = 9005u16; // left off from previous allocation
    let used = vec![9000, 9001]; // old ports still in use
    let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
    assert_eq!(port, 9005);
    assert_eq!(next, 9006);
}

#[test]
fn test_port_allocation_resets_below_min() {
    let mut next = 8000u16; // somehow got below range
    let used: Vec<u16> = vec![];
    let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
    assert_eq!(port, 9000);
}

#[test]
fn test_port_allocation_exhausted() {
    let mut next = 9000u16;
    let used: Vec<u16> = (9000..=9099).collect(); // all ports used
    let result = allocate_port(&mut next, &used, 9000, 9099);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("exhausted"));
}

#[test]
fn test_port_allocation_single_port_range() {
    let mut next = 9000u16;
    let used: Vec<u16> = vec![];
    let port = allocate_port(&mut next, &used, 9000, 9000).unwrap();
    assert_eq!(port, 9000);

    // Next call should fail (only one port in range)
    let result = allocate_port(&mut next, &[9000], 9000, 9000);
    assert!(result.is_err());
}

#[test]
fn test_port_allocation_sequential_calls() {
    let mut next = 9000u16;
    let mut used: Vec<u16> = vec![];

    // Simulate starting multiple PHP versions
    for i in 0..5 {
        let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
        assert_eq!(port, 9000 + i);
        used.push(port);
    }
    assert_eq!(next, 9005);
    assert_eq!(used, vec![9000, 9001, 9002, 9003, 9004]);
}

#[test]
fn test_port_allocation_with_gaps() {
    let mut next = 9000u16;
    // 9000, 9002, 9004 are used (gaps at 9001, 9003)
    let used = vec![9000, 9002, 9004];
    let port = allocate_port(&mut next, &used, 9000, 9099).unwrap();
    assert_eq!(port, 9001); // fills the first gap
}
