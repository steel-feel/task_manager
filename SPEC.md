# Task Manager Technical Specification

## Overview
A task management system with role-based access control (RBAC), 2FA authentication, and per-user result caching.

## Tech Stack
- **Language:** Rust (2024 edition)
- **Framework:** Actix-web
- **Database:** SQLite (via sqlx)
- **Authentication:** JWT + 2FA (Email simulation)
- **Caching:** In-memory (Trait-based for future Redis support)

## 1. Data Models

### User
- `id`: UUID
- `email`: String (Unique)
- `password_hash`: String
- `role`: Enum (Admin, Staff)

### Task
- `id`: UUID
- `title`: String
- `description`: Option<String>
- `status`: String (e.g., "todo", "in_progress", "done")
- `priority`: String (e.g., "high", "medium", "low")
- `due_date`: DateTime
- `assigned_to`: Option<UUID> (Foreign Key to User)
- `created_by`: UUID (Foreign Key to User)

### 2FA Challenge
- `id`: UUID
- `user_id`: UUID
- `code`: String (6 digits)
- `expires_at`: DateTime
- `used`: Boolean

## 2. API Design

### Authentication
- `POST /auth/login`:
    - Request: `email`, `password`
    - Response: `challenge_id`
    - Action: Validates user, generates 2FA code, logs to console.
- `POST /auth/verify-2fa`:
    - Request: `challenge_id`, `code`
    - Response: `access_token` (JWT)
- `GET /dev/email-logs/latest`:
    - Response: `{ "code": "123456" }` (Development only).

### Seeding
- `POST /seed/users`:
    - Action: Creates one Admin and one Staff user ("James Bond").

### Tasks
- `POST /tasks`:
    - Role: Admin only
    - Request: `title`, `description`, `status`, `priority`, `due_date`
    - Response: Task object
- `POST /tasks/assign`:
    - Role: Admin only
    - Request: `task_ids: Vec<UUID>`, `user_id: UUID`
    - Response: Success/Error
    - Action: Updates `assigned_to` and invalidates cache for `user_id`.
- `GET /tasks/view-my-tasks`:
    - Role: Authenticated
    - Response Format:
      ```json
      {
        "user": { "email": "...", "role": "..." },
        "tasks": [ ... ],
        "summary": { "total_assigned_tasks": 3 },
        "cache": { "hit": false }
      }
      ```
    - Logic: Checks per-user in-memory cache using `DashMap`.

## 3. Caching Logic
- Cache Key: `user_id`
- Cache Value: `Vec<Task>`
- Implementation: `DashMap` or similar concurrent hash map.
- Invalidation: Triggered on assignment or task update for the affected user.

## 4. Implementation Plan
1. Project setup & Dependencies.
2. Database schema & Migrations.
3. Auth module (Password hashing, JWT, 2FA).
4. Task module (CRUD, RBAC).
5. Caching layer (Trait + In-memory impl).
6. Validation & Testing flow.

