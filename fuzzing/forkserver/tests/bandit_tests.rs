use differential_harness::bandit::*;

#[test]
fn test_bandit_arm_new() {
    let arm = BanditArm::new();
    assert_eq!(arm.selections, 0);
    assert_eq!(arm.total_reward, 0.0);
    assert_eq!(arm.average_reward(), 0.0);
}

#[test]
fn test_bandit_arm_average_reward() {
    let mut arm = BanditArm::new();

    // Zero selections -> zero average
    assert_eq!(arm.average_reward(), 0.0);

    // Add some rewards
    arm.selections = 10;
    arm.total_reward = 50.0;
    assert_eq!(arm.average_reward(), 5.0);

    // Negative rewards
    arm.total_reward = -20.0;
    assert_eq!(arm.average_reward(), -2.0);
}

#[test]
fn test_ucb1_exploration() {
    let mut arm = BanditArm::new();

    // Unselected arm should have infinite score
    assert_eq!(arm.ucb1_score(100), f64::INFINITY);

    // Once selected, should have finite score
    arm.selections = 1;
    arm.total_reward = 0.0;
    assert!(arm.ucb1_score(100).is_finite());
}

#[test]
fn test_ucb1_exploitation() {
    let mut low_reward = BanditArm::new();
    low_reward.selections = 10;
    low_reward.total_reward = 10.0; // avg = 1.0

    let mut high_reward = BanditArm::new();
    high_reward.selections = 10;
    high_reward.total_reward = 100.0; // avg = 10.0

    // With same number of selections, higher reward should have higher score
    let total = 20;
    assert!(high_reward.ucb1_score(total) > low_reward.ucb1_score(total));
}

#[test]
fn test_ucb1_exploration_bonus() {
    let mut frequently_selected = BanditArm::new();
    frequently_selected.selections = 100;
    frequently_selected.total_reward = 100.0; // avg = 1.0

    let mut rarely_selected = BanditArm::new();
    rarely_selected.selections = 1;
    rarely_selected.total_reward = 1.0; // avg = 1.0

    // With same average reward, rarely selected should have higher score (exploration bonus)
    let total = 101;
    assert!(rarely_selected.ucb1_score(total) > frequently_selected.ucb1_score(total));
}

#[test]
fn test_bandit_scheduler_new() {
    let scheduler = BanditScheduler::new(10);
    assert_eq!(scheduler.num_arms(), 10);
    assert_eq!(scheduler.total_selections(), 0);
    assert_eq!(scheduler.get_last_selected_arm(), None);
}

#[test]
fn test_select_arm_explores_all() {
    let mut scheduler = BanditScheduler::new(5);

    // First 5 selections should explore all arms (in some order)
    let mut selected_arms = vec![];
    for _ in 0..5 {
        let arm = scheduler.select_arm(None);
        selected_arms.push(arm);
    }

    // All arms should have been selected exactly once
    selected_arms.sort();
    assert_eq!(selected_arms, vec![0, 1, 2, 3, 4]);
}

#[test]
fn test_select_arm_updates_counters() {
    let mut scheduler = BanditScheduler::new(3);

    let selected = scheduler.select_arm(None);
    assert_eq!(scheduler.total_selections(), 1);
    assert_eq!(scheduler.get_arm(selected).unwrap().selections, 1);
    assert_eq!(scheduler.get_last_selected_arm(), Some(selected));
}

#[test]
fn test_record_reward() {
    let mut scheduler = BanditScheduler::new(3);

    // Select an arm
    let arm1 = scheduler.select_arm(None);
    scheduler.record_reward(10.0);

    assert_eq!(scheduler.get_arm(arm1).unwrap().total_reward, 10.0);

    // Select another arm
    let arm2 = scheduler.select_arm(None);
    scheduler.record_reward(5.0);

    assert_eq!(scheduler.get_arm(arm2).unwrap().total_reward, 5.0);
    // Previous arm should be unchanged
    assert_eq!(scheduler.get_arm(arm1).unwrap().total_reward, 10.0);
}

#[test]
fn test_record_reward_negative() {
    let mut scheduler = BanditScheduler::new(3);

    let arm = scheduler.select_arm(None);
    scheduler.record_reward(-1.0);

    assert_eq!(scheduler.get_arm(arm).unwrap().total_reward, -1.0);
}

#[test]
fn test_exploitation_after_exploration() {
    let mut scheduler = BanditScheduler::new(3);

    // Explore all arms once
    for _ in 0..3 {
        scheduler.select_arm(None);
        scheduler.record_reward(0.0);
    }

    // Give arm 1 a high reward
    scheduler.select_arm(Some(1));
    scheduler.record_reward(100.0);

    // Next selection should exploit arm 1 (highest reward)
    let mut arm1_selections = 0;
    for _ in 0..10 {
        let selected = scheduler.select_arm(None);
        if selected == 1 {
            arm1_selections += 1;
        }
        scheduler.record_reward(if selected == 1 { 100.0 } else { 0.0 });
    }

    // Arm 1 should be selected more often than others
    assert!(arm1_selections > 5);
}

#[test]
fn test_print_stats_no_panic() {
    let mut scheduler = BanditScheduler::new(5);

    // Should not panic on empty scheduler
    scheduler.print_stats();

    // Should not panic after selections
    for _ in 0..10 {
        scheduler.select_arm(None);
        scheduler.record_reward(5.0);
    }
    scheduler.print_stats();
}

#[test]
fn test_arm_stats_out_of_bounds() {
    let mut scheduler = BanditScheduler::new(3);
    assert!(scheduler.get_arm(10).is_none());
}

#[test]
fn test_record_reward_without_selection() {
    let mut scheduler = BanditScheduler::new(3);

    // Recording reward without selection should not panic
    scheduler.record_reward(10.0);

    // All arms should still have zero reward
    for i in 0..3 {
        assert_eq!(scheduler.get_arm(i).unwrap().total_reward, 0.0);
    }
}

#[test]
fn snapshot_reflects_selections_and_rewards() {
    let mut b = BanditScheduler::new(3);

    // Force-select arm 0 twice and arm 2 once; attribute distinct rewards.
    b.select_arm(Some(0));
    b.record_reward(1.5);
    b.select_arm(Some(0));
    b.record_reward(2.5);
    b.select_arm(Some(2));
    b.record_reward(-1.0);

    let snap = b.snapshot();
    assert_eq!(snap.len(), 3);
    assert_eq!(snap[0], (2, 4.0));
    assert_eq!(snap[1], (0, 0.0));
    assert_eq!(snap[2], (1, -1.0));
}
