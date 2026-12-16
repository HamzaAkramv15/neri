# 0009 Programs Neri did not verify run sandboxed

[Русская версия](0009-sandbox-untrusted-programs.ru.md)
Status: accepted (not built yet: planned with the game layer, P2, and script widgets, P7)
Date: 2026-11-30

## Context
Installers of games from unknown sites, script widgets and downloaded themes are code or data Neri did not write and cannot vouch for.
The vision says nothing leaves the machine unasked and nothing is installed without the person's decision.

## Decision
Every unverified installer and every script widget runs in a sandbox by default (no network unless asked, no access to the home folder
outside what it needs, no access to the session bus). Verified things (signed releases, files the person chose) are not sandboxed.
Downloads are verified; secrets are never logged; decoders and parsers get fuzz targets.

## Consequences
- The first version is narrow and honest about what it covers; claims about security are written next to the check that proves them.
- Games that need more than the sandbox gives are allowed it per game, by the person, with the risk written on the button.
