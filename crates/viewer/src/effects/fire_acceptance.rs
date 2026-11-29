//! Diagnostic Fire binding verification; no presentation or gameplay policy is implied.
use asset_cache::action_effects::{scheduler as vm, Cache, Key};

#[test]
fn owned_fire_scheduler_diagnostic() {
    let Some(path) = std::env::var_os("FFXI_FIRE_ACTION_CACHE") else {
        return;
    };
    let cache = Cache::read(std::path::Path::new(&path)).unwrap();
    for action in [1, 144, 159] {
        assert!(cache
            .entry(Key {
                category: 4,
                action,
                race: 1
            })
            .is_some());
    }
    let entry = cache
        .entry(Key {
            category: 4,
            action: 144,
            race: 1,
        })
        .unwrap();
    assert_eq!(entry.slot, 2944);
    let mut target = vm::Target::default();
    target.actor.entity = 0x01064006;
    target.variables.insert(0x28, vm::Value::Unsigned(0));
    target.variables.insert(0x2d, vm::Value::Unsigned(20));
    let context = vm::Context {
        category: 4,
        targets: vec![target],
        enabled_content: 1,
        seed: 144,
        ..Default::default()
    };
    let evaluation = entry
        .program
        .as_ref()
        .unwrap()
        .evaluate(&context, entry.window);
    let launches: Vec<_> = evaluation
        .tracks
        .iter()
        .flat_map(|t| t.schedule.launches())
        .collect();
    println!(
        "FIRE slot={} window={} launches={} calls={:?} diagnostics={:?}",
        entry.slot,
        entry.window,
        launches.len(),
        evaluation.calls,
        evaluation.diagnostics
    );
}

#[test]
fn owned_fire_target_proxy_trace_stays_diagnostic_only() {
    let Some(path) = std::env::var_os("FFXI_FIRE_ACTION_CACHE") else {
        return;
    };
    let cache = Cache::read(std::path::Path::new(&path)).unwrap();
    let entry = cache
        .entry(Key {
            category: 4,
            action: 144,
            race: 1,
        })
        .unwrap();
    let life = asset_cache::action_effects::holds::ActorHandle {
        entity: 0x01064006,
        generation: 9,
    };
    let mut target = vm::Target::default();
    target.actor.entity = life.entity;
    target.actor.state = Some(life);
    target.variables.insert(0x28, vm::Value::Unsigned(0));
    target.variables.insert(0x2d, vm::Value::Unsigned(20));
    let context = vm::Context {
        category: 4,
        targets: vec![target],
        enabled_content: 1,
        seed: 144,
        trace_target_proxies: true,
        ..Default::default()
    };
    let result = entry
        .program
        .as_ref()
        .unwrap()
        .evaluate(&context, entry.window);
    let capture = result
        .proxy_trace
        .iter()
        .find(|e| e.kind == vm::ProxyTraceKind::Capture)
        .expect("owned Fire target proxy command");
    assert_eq!(capture.at, 0);
    assert_eq!(capture.actor, Some(life));
    assert!(result
        .proxy_trace
        .iter()
        .any(|e| e.owner == capture.owner && matches!(e.kind, vm::ProxyTraceKind::Launch { .. })));
    assert!(result.proxy_trace.iter().any(|e| e.owner == capture.owner
        && e.at == 10
        && e.kind
            == vm::ProxyTraceKind::ColorDrive {
                color: 0x8000_80ff,
                parameter: 0,
                duration: 30
            }));
    assert!(result
        .proxy_trace
        .iter()
        .any(|e| e.owner == capture.owner && e.at == 37 && e.kind == vm::ProxyTraceKind::Restore));
    assert!(result.proxy_trace.iter().any(|e| e.owner == capture.owner
        && e.at == 119
        && e.kind
            == vm::ProxyTraceKind::ColorDrive {
                color: 0x8080_8080,
                parameter: 0,
                duration: 30
            }));
    println!("owned Fire diagnostic proxy trace: {:?}; diagnostics={:?}; no pose capture, rendering, or live Fire admission", result.proxy_trace, result.diagnostics);
}
