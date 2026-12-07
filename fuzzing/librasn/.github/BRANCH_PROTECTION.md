# Branch Protection Setup

This document explains how to configure branch protection rules to require all tests to pass before merging pull requests.

## GitHub Actions Workflow

The repository includes a CI workflow (`.github/workflows/ci.yml`) that runs:

1. **Test Jobs**:
   - `test-rasn`: Runs all rasn tests on stable, beta, and nightly Rust
   - `test-compiler`: Runs all compiler tests on stable, beta, and nightly Rust

2. **Lint Job**:
   - Checks code formatting with `rustfmt`
   - Runs `clippy` linter with warnings as errors

3. **Check Warnings**:
   - Ensures no compiler warnings are present in the codebase

4. **All Tests Pass**:
   - Final required status check that ensures all above jobs succeed

## Setting Up Branch Protection

To require all tests to pass before merging PRs:

### 1. Navigate to Repository Settings
- Go to your repository on GitHub
- Click **Settings** → **Branches**

### 2. Add Branch Protection Rule
- Click **Add rule** or **Add branch protection rule**
- For **Branch name pattern**, enter: `main` (or `master` depending on your default branch)

### 3. Configure Protection Settings

Enable the following options:

#### ✅ Require a pull request before merging
- ✅ Require approvals (optional, but recommended: 1 approval)
- ✅ Dismiss stale pull request approvals when new commits are pushed

#### ✅ Require status checks to pass before merging
- ✅ Require branches to be up to date before merging
- In the status checks search box, add: **All tests pass**

  > **Important**: This is the final job in the CI workflow that ensures all other jobs (test-rasn, test-compiler, lint, check-warnings) have passed successfully.

#### ✅ Require conversation resolution before merging (optional but recommended)

#### ✅ Do not allow bypassing the above settings (recommended)

### 4. Save Changes
- Scroll to the bottom and click **Create** or **Save changes**

## What This Protects Against

With this configuration:

- ❌ PRs cannot be merged if any tests fail
- ❌ PRs cannot be merged if code doesn't pass linting
- ❌ PRs cannot be merged if there are compiler warnings
- ❌ PRs cannot be merged if code formatting is incorrect
- ✅ Only PRs with all checks passing can be merged

## Testing the Setup

To verify the branch protection is working:

1. Create a test branch and introduce a failing test
2. Open a pull request
3. You should see the "All tests pass" check fail
4. The merge button should be blocked with a message indicating required status checks must pass

## Bypassing (Not Recommended)

Repository administrators can bypass branch protection rules by checking "Include administrators" in the branch protection settings. This is **not recommended** as it defeats the purpose of CI/CD.

## Additional Recommendations

### Enable Auto-merge
Consider enabling auto-merge for PRs that meet all requirements:
- Go to Settings → General
- Enable "Allow auto-merge"

### Require Linear History
To keep a clean git history:
- Enable "Require linear history" in branch protection settings
- This prevents merge commits and requires rebase or squash merging

### Code Owners (Optional)
Create a `.github/CODEOWNERS` file to automatically request reviews from specific people or teams for different parts of the codebase.

## Troubleshooting

### Status check doesn't appear
- The status check "All tests pass" will only appear after the workflow has run at least once
- Push a commit or create a PR to trigger the workflow
- After the first run, the status check will be available in the branch protection settings

### Workflow not running
- Ensure the workflow file is on the main/master branch
- Check Actions tab for any errors
- Verify workflow permissions in Settings → Actions → General

## Support

For more information about GitHub branch protection:
- [GitHub Docs: Branch Protection Rules](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
- [GitHub Docs: Required Status Checks](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches#require-status-checks-before-merging)
