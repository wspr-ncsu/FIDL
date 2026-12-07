use crate::job::{JobResult, JobStatus};
use kdam::{tqdm, BarExt};
use std::fmt;
use std::time::{Duration, Instant};

/// Progress tracker for fuzzing jobs
pub struct ProgressTracker {
    total: usize,
    results: Vec<JobResult>,
    start_time: Instant,
    pb: Option<kdam::Bar>,
}

/// Statistics about completed fuzzing jobs
#[derive(Debug, Clone)]
pub struct Statistics {
    pub total_jobs: usize,
    pub completed_jobs: usize,
    pub successful_jobs: usize,
    pub failed_jobs: usize,
    pub total_time_seconds: u64,
    pub total_job_time_seconds: u64,
}

impl fmt::Display for Statistics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "=== Fuzzing Statistics ===")?;
        writeln!(f, "Total Jobs: {}", self.total_jobs)?;
        writeln!(f, "Completed: {}", self.completed_jobs)?;
        writeln!(
            f,
            "Successful (execution limit reached): {}",
            self.successful_jobs
        )?;
        writeln!(f, "Failed (exited early): {}", self.failed_jobs)?;
        writeln!(
            f,
            "Total Elapsed Time: {}",
            humantime::format_duration(Duration::from_secs(self.total_time_seconds))
        )?;
        writeln!(
            f,
            "Total Job Time (summed): {}",
            humantime::format_duration(Duration::from_secs(self.total_job_time_seconds))
        )?;

        if self.completed_jobs > 0 {
            let avg_time = self.total_job_time_seconds / self.completed_jobs as u64;
            writeln!(
                f,
                "Average Time per Job: {}",
                humantime::format_duration(Duration::from_secs(avg_time))
            )?;
        }

        Ok(())
    }
}

impl ProgressTracker {
    /// Create a new progress tracker with a progress bar
    pub fn new(total_jobs: usize) -> Self {
        let pb = tqdm!(total = total_jobs, desc = "Fuzzing Jobs");
        Self {
            total: total_jobs,
            results: Vec::new(),
            start_time: Instant::now(),
            pb: Some(pb),
        }
    }

    /// Record a job result and update the progress bar
    pub fn record_result(&mut self, result: JobResult) {
        self.results.push(result);

        // Calculate statistics before borrowing pb
        let stats = self.calculate_statistics();
        let postfix = format!(
            "Success: {}, Failed: {}",
            stats.successful_jobs, stats.failed_jobs
        );

        // Update progress bar
        if let Some(pb) = &mut self.pb {
            let _ = pb.update(1);
            let _ = pb.set_postfix(&postfix);
        }
    }

    /// Get total number of jobs
    pub fn total_jobs(&self) -> usize {
        self.total
    }

    /// Get number of completed jobs
    pub fn completed_jobs(&self) -> usize {
        self.results.len()
    }

    /// Get number of remaining jobs
    pub fn remaining_jobs(&self) -> usize {
        self.total.saturating_sub(self.results.len())
    }

    /// Get progress percentage
    pub fn progress_percentage(&self) -> f64 {
        if self.total == 0 {
            return 100.0;
        }
        (self.completed_jobs() as f64 / self.total as f64) * 100.0
    }

    /// Get all recorded results
    pub fn get_results(&self) -> &[JobResult] {
        &self.results
    }

    /// Calculate statistics from completed jobs
    pub fn calculate_statistics(&self) -> Statistics {
        let mut successful = 0;
        let mut failed = 0;
        let mut total_time = 0;

        for result in &self.results {
            match result.status {
                JobStatus::Completed => successful += 1,
                JobStatus::Failed(_) => failed += 1,
                _ => {}
            }
            total_time += result.duration_seconds;
        }

        Statistics {
            total_jobs: self.total,
            completed_jobs: self.completed_jobs(),
            successful_jobs: successful,
            failed_jobs: failed,
            total_time_seconds: self.elapsed_time(),
            total_job_time_seconds: total_time,
        }
    }

    /// Estimate time remaining based on average job duration
    pub fn estimated_time_remaining(&self) -> Option<u64> {
        if self.results.is_empty() {
            return None;
        }

        let total_time: u64 = self.results.iter().map(|r| r.duration_seconds).sum();
        let avg_time = total_time / self.results.len() as u64;
        let remaining = self.remaining_jobs() as u64;

        Some(avg_time * remaining)
    }

    /// Get elapsed time since start
    pub fn elapsed_time(&self) -> u64 {
        self.start_time.elapsed().as_secs()
    }

    /// Print current progress
    pub fn print_progress(&mut self) {
        // With kdam, progress is displayed automatically via the progress bar
        // This method can be used to write additional status messages

        // Calculate all values before borrowing pb
        let stats = self.calculate_statistics();
        let elapsed = self.elapsed_time();
        let msg = format!(
            "Elapsed: {} | Success: {} | Failed: {}",
            humantime::format_duration(Duration::from_secs(elapsed)),
            stats.successful_jobs,
            stats.failed_jobs
        );

        if let Some(pb) = &mut self.pb {
            let _ = pb.write(msg);
        } else {
            // Fallback to println if no progress bar
            let percentage = self.progress_percentage();
            let completed = self.completed_jobs();
            let total = self.total_jobs();
            let remaining = self.remaining_jobs();

            println!("\n=== Progress ===");
            println!("Completed: {}/{} ({:.1}%)", completed, total, percentage);
            println!("Remaining: {}", remaining);

            if let Some(est_remaining) = self.estimated_time_remaining() {
                println!(
                    "Estimated time remaining: {}",
                    humantime::format_duration(Duration::from_secs(est_remaining))
                );
            }

            println!(
                "Elapsed time: {}",
                humantime::format_duration(Duration::from_secs(self.elapsed_time()))
            );

            let stats = self.calculate_statistics();
            println!(
                "Successful jobs (execution limit reached): {},",
                stats.successful_jobs
            );
            println!("Failed jobs (exited early): {}", stats.failed_jobs);
        }
    }

    /// Print final summary
    pub fn print_summary(&self) {
        let stats = self.calculate_statistics();
        println!("\n{}", stats);
    }
}
