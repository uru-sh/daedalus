# Gatus

Asks every published address from the outside, as a browser at home does: name, proxy, certificate,
app. The list is made from `fleet.webApps`.

## Traps

- **Green means that something answered.** Any status under 500 passes, so a 404 does too. Give each
  app a `healthPath` that fails when the app fails, not a file or a page the proxy could answer.
- For a gated app, the `healthPath` is let through the gate. Without it the check would only test the
  sign-in page.
- **Do not give it `--dns`.** Its questions go through the bridge's own resolver; sent straight to the
  home's DNS they timed out.
- `allowedSubjects` is not optional: without it everyone with an account gets in.
- It dies if it cannot read Pocket ID's settings at start (`fleet.sso.discoveryConsumers`).

## Decided

- It sends no alerts. Grafana reads its numbers and sends them all.
