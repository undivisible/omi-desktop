# INV-UI-1: No purple; neutral accents

**Status:** locked
**Statement:** Purple is off-brand. UI accents and primary actions use white or neutral treatments, not purple hues, glows, or gradients.

## MUST NOT

- Use purple in UI icons, accents, glows, hover states, or gradients.
- Introduce purple system colors or theme tokens.

## Surfaces

- `desktop/tauri-app/src/**`

## Guard

Review changed Svelte and CSS files for the policy. The shared theme is `desktop/tauri-app/src/theme.css`.

## PR rule

Name `INV-UI-1` only when changing the brand-color policy.
