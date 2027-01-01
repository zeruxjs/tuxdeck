// SPDX-License-Identifier: GPL-2.0-only
// Single-threaded deterministic workqueue. No device or kernel access.
#include <assert.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef uint64_t u64;
#define U64_MAX UINT64_MAX
static unsigned long jiffies;
#define msecs_to_jiffies(ms) (ms)
#define time_after_eq(a,b) ((long)((a)-(b)) >= 0)
struct mutex { bool held; };
#define mutex_init(m) ((m)->held = false)
#define mutex_lock(m) do { assert(!(m)->held); (m)->held = true; } while (0)
#define lockdep_assert_held(m) assert((m)->held)
#define mutex_unlock(m) do { assert((m)->held); (m)->held = false; } while (0)

struct work_struct { void (*run)(struct work_struct *); };
struct delayed_work { struct work_struct work; unsigned long due; bool pending; };
#define container_of(p,t,m) ((t *)((char *)(p) - offsetof(t,m)))
#define to_delayed_work(p) container_of(p, struct delayed_work, work)
#define INIT_DELAYED_WORK(t,f) ((t)->work.run = (f))
#define mod_delayed_work(q,t,d) do { (t)->pending = true; (t)->due = jiffies + (d); } while (0)
#define cancel_delayed_work_sync(t) ((t)->pending = false)

#include "../../packaging/kernel/an515-56/guard/fan_guard.c"

struct fixture { int fault, fail_cpu, restores[2]; };
static int check(void *device) { return ((struct fixture *)device)->fault; }
static int restore(void *device, unsigned int channel)
{
	struct fixture *f = device;
	assert(channel < 2);
	f->restores[channel]++;
	return channel ? 0 : f->fail_cpu;
}
static int slow_change(void *device, const void *plan)
{
	assert(device && plan);
	jiffies += TD_LEASE_MS;
	return 0;
}
static void tick(struct delayed_work *timer)
{
	assert(timer->pending);
	jiffies = timer->due;
	timer->pending = false;
	timer->work.run(&timer->work);
}

int main(void)
{
	struct td_guard g;
	struct fixture f = {0};
	const struct td_guard_ops ops = {check, restore};
	u64 first, next;
	assert(!td_guard_init(&g, &ops, &f));
	assert(!td_guard_acquire(&g, &first));
	for (int i = 0; i < TD_LEASE_MS / TD_CHECK_MS; i++)
		tick(&g.timer);
	assert(!g.armed && f.restores[0] == 1 && f.restores[1] == 1);
	assert(!td_guard_acquire(&g, &next));
	assert(td_guard_renew(&g, first) == -ESTALE);
	f.fault = -EIO;
	f.fail_cpu = -EIO;
	tick(&g.timer);
	assert(g.recovering && f.restores[1] == 2);
	assert(td_guard_quiesce(&g) == -EIO);
	assert(td_guard_resume(&g) == -EBUSY);
	f.fail_cpu = 0;
	tick(&g.timer);
	assert(!g.armed && f.restores[0] == 4 && f.restores[1] == 4);
	assert(td_guard_resume(&g) == -EIO);
	f.fault = 0;
	assert(!td_guard_resume(&g) && !g.armed);
	assert(!td_guard_acquire(&g, &next));
	assert(td_guard_change(&g, next, slow_change, &f) == -ETIME);
	assert(!g.armed && f.restores[0] == 5 && f.restores[1] == 5);
	assert(!td_guard_quiesce(&g) && !g.timer.pending);
}
