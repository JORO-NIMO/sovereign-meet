---
trigger: always_on
description: Sovereign Meet branding, color scheme, typography, and signup/lobby invariants.
---

# Sovereign Meet Style & UX Invariants

1. **No em-dashes**: Never use em-dashes (`—`) in UI copy, docs, README, or package metadata. Use `-`, `:`, or commas instead.
2. **Green and white palette**: Use a clean white background and forest/leaf green accents. Never use navy blue or dark-navy themes.
3. **Branding & attribution**: Name the product **Sovereign Meet**, linked to **ugadocs.dev** as part of **Project 4 - Open-Sourcing Office Tools**. Never re-introduce legacy `Channels` (LinkedIn, X/Twitter, GitHub) or `Policies` (Privacy Policy, Terms of Governance, Security Notice, Cookie Policy) footers.
4. **Email confirmation required**: All online signups (organisation creation and invite redemption) must confirm their email address before signing in.
5. **Lobby identity & error UX**: Display the user's display name/email and organisation name in the Lobby (never raw `user_id`), include basic pre-join settings (display name, mic/camera defaults, caption language), and surface exact server JSON error messages in the UI.
