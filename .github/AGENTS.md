# GitHub Workflow Guide

`.github/workflows/tauri.yml` is the product CI surface for this fork. Keep it aligned with the root `Makefile`, use Bun for frontend commands, and use Cargo for Rust commands.

Do not add deployment, backend, Flutter, Swift desktop, Windows, or legacy mobile workflows. Keep CI focused on the Tauri application and its Rust command boundary.
