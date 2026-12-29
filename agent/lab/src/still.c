// The monotonic clock of a computer that slept: a jump of more than 5 s
// between two looks (the pause) is taken out, as Linux and macOS do.
#define _GNU_SOURCE
#include <stdatomic.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>
static _Atomic long long last, slept;
int clock_gettime(clockid_t id, struct timespec *t) {
  int r = syscall(SYS_clock_gettime, id, t);
  if (r || id != CLOCK_MONOTONIC) return r;
  long long now = t->tv_sec * 1000000000LL + t->tv_nsec, was = atomic_load(&last);
  if (was && now - was > 5000000000LL) {
    if (atomic_compare_exchange_strong(&last, &was, now)) atomic_fetch_add(&slept, now - was);
  } else if (now > was) atomic_compare_exchange_strong(&last, &was, now);
  now -= atomic_load(&slept);
  t->tv_sec = now / 1000000000LL; t->tv_nsec = now % 1000000000LL;
  return 0;
}
