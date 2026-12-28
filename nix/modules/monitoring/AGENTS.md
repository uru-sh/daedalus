# Monitoring

Prometheus, Grafana and node-exporter, the alert rules, and `host-liveness-exporter`, which reads
what no ready-made exporter can: each container's state and use.

## Traps

**Dashboards and alerts**

- **Every alert rule needs `instant: true` on its query.** Without it the rule fails now and then
  with `only reduced data can be alerted on`, and rules written the same way seem fine. The window
  is already inside the query (`rate[5m]`).
- **Grafana never deletes a provisioned dashboard**, not when its file goes and not from its pages.
  A file that moves makes a second record, and the dashboard then answers 500. The way out: rename
  the provider in `assets/provisioning/dashboards/home-server.yaml`. So choose a `uid` to keep.
- A `DatasourceError` mail carries the broken rule's summary, and looks like another alert. The real
  error is in its `Err` line. To see every rule: `/api/prometheus/grafana/api/v1/rules`, `health`.
- A changed file restarts the container at the next rebuild. A change made in the pages is lost.

**The numbers**

- **Memory at its limit is normal.** It counts the file cache. `container_oom_kills_total` says
  whether the limit is too low.
- The container numbers come once a minute: a `rate` over a shorter time is noise.
- A container without a limit has no limit series; it is not zero.
- A container in another's network has no network numbers. The owner of the network counts for all.
- `container_up` lists every declared container, so a new app is watched without a line.

## Decided

- Grafana sends the alerts, Gatus sends none: one way out for mail.
- The exporter's files are in `/var/lib/node-exporter`: in the state folder every minute would go
  into the snapshots, and `/run` is emptied at each rebuild.
- Two pings, the router and one address beyond it. Together they say who is at fault. By address,
  so that a DNS fault does not look like a cut line.
- Prometheus is not reloaded over the network (`--web.enable-lifecycle` is off).
