# Kicks

The local search has given up: no small change makes the tour shorter. What now?

We could start all over with another tour. But that would be a waste, because nearly everything in our tour is fine already. It is much better to **break it a little**, let the local search repair it, and hope that it ends up in a better place. This is a **kick**.

## Local kicks

### How to break a tour

The kick should not be too small, or the local search just undoes it. And it should not be too large, or we lose what we have achieved. The classic is the **double bridge**: cut the tour into four parts and visit them in the order 1, 4, 3, 2.

```{image} ../_static/double-bridge.svg
:alt: A circle cut into four stretches. After the double bridge they are visited in the order 1, 4, 3, 2, and each keeps its direction
:width: 480px
```

Why this one? It changes only four edges, but the [chains](local-search.md#more-edges-follow-the-chain) of the local search **cannot build it**, and so they cannot simply undo it either. It consists of two separate exchanges. Each of them alone breaks the tour into two circles, and there is no chain that leads from the first to the second.

### Keep it local

If we cut at four random places on the map, we get four horribly long edges. The local search then spends all its time on repairing the damage.

So the four cuts should be **close together**. `solve` picks a city and sends out three drunk walkers from there. Each one stumbles about 10 steps from candidate to candidate. Wherever they end up, we cut.

```{image} ../_static/kick.svg
:alt: A detail of a tour before the kick, after it with four long edges, and after the repair, which is slightly shorter than before
```

Kick, repair, a tiny bit shorter. Now do this again and again. Since everything happens in one small area, a kick does not get much slower on a large map. With 10,000 uniform cities, `solve` made about 17,000 kicks **per second** in our tests.

### Where to kick?

For every second kick, the place is just random. For the others, `solve` looks at 8 random cities and picks the one with the largest **detour**, i.e., the one whose next city is much farther away than its best candidate. The intuition is that it is more promising to kick where things look bad. To be honest, we could [not measure](index.md#what-is-each-trick-worth) that this helps.

## Keep or undo?

After the repair, we compare the tour to the one before the kick. If it is shorter, we keep it, of course. If it is longer, we undo everything. Right?

Not always! If we only accept improvements, we get stuck again, just a bit later. Sometimes you have to **take one step back to take two steps forward**. So `solve` also accepts worse tours now and then: one that is longer by *d* gets accepted with probability

> exp(−*d* / *T*).

A little worse is often okay, much worse is almost never okay. The number *T* is called the **temperature**, and it decides how tolerant we are. The idea is called **simulated annealing**, and it comes from cooling metal: in hot metal, the atoms move around freely, and if it cools down slowly, they settle in a nice and regular structure.

`solve` does the same. It starts warm, and the temperature falls evenly to zero until the time is up. First explore, then polish.

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/cooling.jpg" src="../_static/cooling.mp4" aria-label="Animation: the tour changes at one place after another. Its length goes up and down at first and then only falls"></video>
```

See how the blue line goes up from time to time? Those are the steps back.

How warm should we start? That depends on how much time there is. The temperature is measured in average edges of the tour. For coordinates, it is 0.1 for each millisecond that we have per city, but at least 0.1 and at most 1. If you are in a hurry, you should not wander around.

This has two consequences that you should know about:

- **The time budget is not just a deadline, it sets the plan.** If you stop a run of 60 seconds after 10 seconds, it is still warm and exploring. A run of 10 seconds is done with that and has polished its tour.
- **You get the tour at the end, not the best one ever seen.** On one core, `solve` does not even remember the best one. That sounds strange, but in the end the temperature is so low that the two are usually the same, or very close.

## Route kicks

### When local kicks fail

Now imagine cities in clusters, like islands. A tour has two levels then. *Within* an island, there are many short edges, and local kicks do a great job. *Between* the islands, there are only a few long edges, the ferries. They determine **in which order we visit the islands**. Let us call this the **route**.

A bad route is a real trap. To repair it, you often have to rebook several ferries at the same time. A local kick would have to hit all of them by accident. During development, `solve` came back with nearly the same bad route in each run on one such instance, no matter how long it searched.

### Kick the ferries

The solution is a kick that ignores the islands and **only touches long edges**. An edge counts as long if it exceeds the shortest candidate edge at both of its cities by more than 5 average edges. A route kick works like this:

1. Pick a random long edge.
2. Pick 1 to 3 more from the 8 long edges that are closest to it.
3. Remove them all and connect the loose ends at random. Try this 4 times and take the shortest version.
4. Let the local search clean up.

```{image} ../_static/route-kick.svg
:alt: 22 clusters. The kick replaces long edges between some of them, and after the repair the clusters are visited in a better order
```

On the left, 60 local kicks were not enough to find a better order. Then a single route kick replaced the ferries in orange, and after the repair, the tour is 2% shorter.

A few details:

- **Route kicks have their own, higher temperature.** Changing a ferry changes the length a lot. With the normal temperature, hardly any change would ever be accepted.
- **They get at most 60% of the time**, because the islands need attention as well.
- **No ferries, no route kicks.** If the cities are spread evenly, there are no long edges, and all the time goes into local kicks.

On clustered cities, this is the most valuable of all the extra tricks. But it is no silver bullet: on some instances, `solve` still gets [trapped](../performance.md#known-limits) in a poor route.
