#[cfg(target_os = "linux")]
pub fn asks_for_no_core_dump() {
    use rustix::process::{DumpableBehavior, set_dumpable_behavior};

    set_dumpable_behavior(DumpableBehavior::NotDumpable)
        .expect("a process may refuse to be dumped");
}

#[cfg(not(target_os = "linux"))]
pub fn asks_for_no_core_dump() {}

#[cfg(target_os = "linux")]
pub fn hold_memory_to(more: u64) {
    use rustix::process::{Resource, getrlimit, setrlimit};

    let held = held_already();
    let mut limit = getrlimit(Resource::Data);

    limit.current = Some(held + more);
    setrlimit(Resource::Data, limit).expect("a process may lower its own limit");
}

#[cfg(target_os = "linux")]
fn held_already() -> u64 {
    const FIELD: &str = "VmData:";

    let status = std::fs::read_to_string("/proc/self/status").expect("the process's own status");

    let kilobytes: u64 = status
        .lines()
        .find_map(|line| line.strip_prefix(FIELD))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|number| number.parse().ok())
        .expect("the size of the process's data");

    kilobytes << 10
}

#[cfg(not(target_os = "linux"))]
pub fn hold_memory_to(_more: u64) {}
