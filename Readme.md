# Task Manager

## Project Description
Project is about simple task management workflow. two user type admin and worker.

## Tech stack
- Rust
- actix
- sqlite database

## Auth
It should use 2FA for login using email (abstract the part of sending email with console log for now). This login challenge Id against the login code from 2FA sucess should respond with JWT token.

## Expected API Shape
The exact route names can vary slightly, but the following capabilities must exist.

POST /seed/users - Create Admin and James Bond users for validation.
POST /auth/login - Validate email/password, create a 2FA challenge, and trigger an email code.
GET /dev/email-logs/latest - Development-only endpoint to view the latest sent verification code.
POST /auth/verify-2fa - Verify the code and return a JWT access token.
POST /tasks - Create a task. Admin only.
POST /tasks/assign - Assign selected tasks to James Bond. Admin only.
GET /tasks/view-my-tasks - Return tasks assigned to the logged-in user, with cache metadata. must use caching per user. The first request should load from the database and return cache.hit = false.
The second identical request should return from cache and return cache.hit = true.
When tasks are assigned or updated, the affected user task cache must be invalidated.
use In-memory cache (for now, must be swapable with redis later).

## Business Rules
- Users have roles: admin or staff.
- Only Admin can create tasks.
- Only Admin can assign tasks.
- Employee must not be able to create tasks.
- Employee must only see tasks assigned to him.
- The view-my-tasks response must be generated from the database, not hardcoded.

## Testing
- create 1 admin and 1 employee named "James bond"
- Login creates a 2FA challenge and does not immediately return a JWT.
- Correct 2FA code returns a JWT.
- Incorrect, expired, or reused 2FA codes are rejected.
- Admin can create 5 tasks.
- Admin can assign exactly 3 tasks to James Bond.
- James Bond cannot create a task.
- James Bond can view exactly 3 assigned tasks.
- Calling view-my-tasks twice shows cache.hit false, then true.
- Task assignment/update invalidates the affected cache.
- Exactly 5 tasks must be created during the validation flow.
- Exactly 3 tasks must be assigned to Employee.

