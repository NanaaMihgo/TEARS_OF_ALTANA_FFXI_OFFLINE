// Independently authored local slice. Stable family1 stage/NPC/item ids.
// Only host-validated Talk(0) and fresh Victory(1) and explicit RepeatHunt(2) events reach these rules.
fn stage_count() { 7 }
fn npc_ids() { [1, 2, 3] }
fn npc_name(npc) { switch npc { 1 => "Guide", 2 => "Scout", 3 => "Rival", _ => "" } }
fn target(stage) { switch stage { 0 => 1, 1 => 2, 2 => 1, 3 => 1, 4 => 3, 5 => 1, _ => 0 } }
// [next stage, reward item (0 none, 1 token, 2 salve, 3 blade), quantity]
fn event(stage, npc, kind) {
    if kind == 2 { if stage == 6 && npc == 1 { return [4, 0, 0]; } return [stage, 0, 0]; }
    if kind == 1 { if stage == 4 && npc == 3 { return [5, 0, 0]; } return [stage, 0, 0]; }
    switch stage * 10 + npc {
        1 => [1, 0, 0],
        12 => [2, 0, 0],
        21 => [3, 1, 1],
        31 => [4, 0, 0],
        51 => [6, 2, 2],
        _ => [stage, 0, 0]
    }
}
fn pages(stage, npc) {
    if npc == 3 { return []; }
    switch stage * 10 + npc {
        1 => ["Welcome, traveler. Speak with me to begin your first trail task.", "Visit the Scout along the trail, then return here."],
        11 => ["Welcome, traveler. Your first task is to meet the Scout.", "Follow the objective distance and coordinates to the Scout. Return after you speak."],
        2 => ["Hello, traveler. The Guide has a task for you.", "Speak with the Guide first, then come back."],
        12 => ["You found me! The forest trail is open for exploration.", "Return to the Guide with my report. Your objective has been updated."],
        22 => ["You found me! The forest trail is open for exploration.", "Return to the Guide with my report. Your objective has been updated."],
        21 => ["The Scout's report is welcome. Your task is complete.", "You earned one trail token. Save with F5 to keep your progress."],
        31 => ["Your first trail task is complete. Speak with me again to accept a forest hunt.", "G trades your token for salves and a blade after dialogue. X equips it; F5 saves."],
        41 => ["The Rival threatens the forest trail. Defeat it after accepting this hunt, then report to me.", "Your reward is two training salves. Trade your token with G and equip with X if needed. F5 saves."],
        42 => ["The Guide's hunt needs a new victory over Rival. Spar with me to prepare if needed.", "Fight within reach, watch your HP, and flee toward home if the encounter turns against you."],
        51 => ["Rival is defeated. Your report is ready for collection.", "Make room for two training salves, close dialogue, then speak with me again to collect."],
        52 => ["You defeated Rival for the forest hunt.", "Return to Guide for your two-salve supply reward."],
        61 => ["The trail is safer. Your hunt is complete and two training salves were delivered.", "F5 keeps your progress. Close dialogue and press L nearby to take another hunt. Each needs a new Rival victory."],
        62 => ["Well done completing the forest hunt.", "Keep practicing and exploring the forest."],
        32 => ["Good work on your first trail task.", "Enjoy your travels through the forest."],
        _ => ["Safe travels.", "Explore the trail at your own pace."]
    }
}
