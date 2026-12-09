# Automation evidence archive

This directory preserves historical automation artifacts that are not part of
the active `docs/automations/` round-name contract. `automation-rounds` scans
only direct files in that directory, so archived evidence remains auditable
without blocking N_auto computation.

- `2026-12-07-skipped-0500.md`: valid final-slot evidence whose historical
  filename was not one of the accepted direct names. It was archived unchanged
  on 2026-12-09 after `automation-rounds --run-date 2026-12-08` reported it as
  an unexpected direct file.
