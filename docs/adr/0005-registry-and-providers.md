# 0005 Surfaces, actions and data come from one registry, one surface per widget

[Русская версия](0005-registry-and-providers.ru.md)
Status: accepted
Date: 2026-11-30

## Context
The bar, the dock, the tray, widgets, the launcher and the settings search each grew their own list of things that can be shown or run.
Adding one thing meant touching many files and the lists drifted apart.

## Decision
There is one registry of actions (things that can be run, with a name, keys and a place in search) and providers (things that can be shown,
with a size and a refresh rule). A widget has one surface (decision D-004): it is not drawn twice in two different ways. Services that would
need version counters to stay in step were not built (D-010).

## Consequences
- A new setting, action or widget is one row in the registry and appears in search, the settings page and the bar editor from it.
- Apps can contribute and consume actions through the same registry (planned: external providers with permission manifests).
- The registry must stay a small, boring data structure; it is not a plugin framework.
