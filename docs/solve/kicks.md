# Kicks

The local search has given up: no small change makes the tour shorter. What now?

Kicks are one answer, and [many tours](many-tours.md) are the other one. `solve` uses both. Kicks are easier to understand, so let us start with them. And [they are worth more](index.md#what-is-each-trick-worth) than all the other tricks that come after the local search. In one sentence: **break a small part of the tour on purpose, repair it, and keep the result if you like it.** Why on earth should breaking something help?

## The idea

### Stuck in a valley

Imagine all possible tours as a landscape, where the height is the length of the tour. We are looking for the deepest valley, and the local search is a ball that rolls downhill:

```{image} ../_static/landscape.svg
:alt: A curve with several valleys. A ball is stuck in one of them. A kick pushes it over the next hill, and the local search lets it roll down into a deeper valley
:width: 620px
```

The ball stops in the first valley it reaches. There may be a deeper one right behind the next hill, but the ball does not know that, and it cannot roll uphill. So we **kick** it. If it flies over the hill, it rolls down into a new valley. If the new one is deeper, great. If not, we put the ball back and kick again.

**Note:** The picture is a simplification. There is no real order of tours from left to right, and a tour has many more than two neighbours. But "stuck in a valley" describes the situation pretty well.

### A kick in slow motion

Here are three kicks on the same tour. Orange is what the kick breaks, and blue is what the local search repairs:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/slow-kicks.jpg" src="../_static/slow-kicks.mp4" aria-label="Animation: three kicks on the same tour. After the repair, the first leads back to the old tour, the second to a longer one and the third to a shorter one"></video>
```

These are the three things that can happen:

1. **We are back where we started.** The local search has repaired the tour exactly as it was before. Nothing gained, nothing lost.
2. **The tour got longer.** We most likely undo the kick.
3. **The tour got shorter.** We keep it!

How often does each of them happen? We kicked one freshly repaired tour through 200 cities 1,500 times, always from the same starting point: 66% of the kicks led back to the old tour, 23% to a longer one, and 11% to a shorter one. And the better the tour already is, the rarer the third case gets.

So **most kicks are useless**. That is fine, because they are incredibly cheap: with 10,000 uniform cities, `solve` made about 17,000 of them **per second** in our tests. It is a lottery with bad odds, but the tickets are nearly free, and we never have to keep a blank.

### Why not just start again?

We could also build a completely new tour, run the local search, and keep the best of many attempts. This is the obvious idea, but it has a big problem: it **throws away everything** that was good already.

Imagine that your tour consists of 10 regions, and the local search gets each region right with a probability of 50%. If you start again each time, all 10 have to be right **at once**. This happens once in 1,024 attempts. With kicks, you can fix one region after the other and keep those that are right. Then about 20 attempts are enough. Of course, real regions are not independent like this, but you get the idea.

We tried it with our small Python model, and gave both methods about the same amount of work. For 200 cities, they were about equal. For 1,000 cities, the tours from kicks were shorter by 0.4%, 0.7% and 1.3% on three instances. The larger the map, the worse it is to start from scratch.

## Local kicks

So how do we kick a tour? This is a matter of balance:

- **Too weak**, and the local search undoes it right away. The ball rolls back into the same valley.
- **Too strong**, and we destroy what we have achieved. This is not much better than starting again.

### The double bridge

The classic kick is called the **double bridge**. Cut the tour into four parts, and put them together in another order: first 1, then 4, then 3, then 2.

```{image} ../_static/double-bridge.svg
:alt: A circle cut into four stretches. After the double bridge they are visited in the order 1, 4, 3, 2, and each keeps its direction
:width: 480px
```

**Example:** take the tour ABCDEFGH and cut it into AB, CD, EF and GH. After the kick, it is AB–GH–EF–CD. Within the parts, nothing has changed, and no part was turned around. Only four edges are new.

But why this one, and not any other change of four edges? Because it is a **blind spot** of the local search. Look at how it is built:

```{image} ../_static/half-bridge.svg
:alt: A tour through eight cities. The first exchange of two edges leaves two separate circles. The second exchange of two edges connects them to a single tour again
```

It consists of two separate exchanges with two edges each. The first one breaks the tour into two circles, and the second one glues them together again. (Now you also see where the name comes from: the two circles are connected by two bridges.)

The [local search](local-search.md#more-edges-follow-the-chain) works with chains, where each new edge starts at the loose end that the last one left behind. But there is no chain from the first exchange to the second one: they do not share a city. So the local search **cannot build a double bridge in a single move, and cannot take it back in a single move** either. The kick takes us to a place that the local search could not have reached on its own, and that is exactly what we want.

It can still find its way back with several moves, as in the first kick of the animation. It just does not have to.

### Keep it local

If we cut at four random places on the map, we get four horribly long edges. The local search then spends all its time on repairing the damage, and mostly ends up where it was before.

So the four cuts should be **close together**. `solve` picks a city and sends out three drunk walkers from there. Each one stumbles about 10 steps from candidate to candidate. We cut at the first city and wherever the three end up.

```{image} ../_static/kick.svg
:alt: A detail of a tour before the kick, after it with four long edges, and after the repair, which is slightly shorter than before
```

This has another big advantage. The kick only touches a small area, so only the cities there go on the [to-do list](local-search.md#only-look-where-something-happened) of the local search. The rest of the map is not even looked at. That is why a kick is so cheap, and why it does not get much more expensive on a larger map.

### Where to kick?

For every second kick, the place is just random. For the others, `solve` looks at 8 random cities and picks the one with the largest **detour**, i.e., the one where going to the next city costs much more than going to its best candidate, prices included. The intuition is that it is more promising to kick where things look bad. To be honest, we could [not measure](index.md#what-is-each-trick-worth) that this helps.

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
- **You get the tour at the end, not the best one ever seen.** That sounds strange, but in the end the temperature is so low that the two are usually the same, or very close. Only at the three moments when the cores [put their tours together](variants.md#several-cores), the best one is never lost.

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

Blue edges are the ferries, i.e., the edges that count as long. (Some islands are so close to each other that the edge between them stays below the limit. These edges are gray, and a route kick leaves them alone.) On the left, 60 local kicks were not enough to find a better order. Now this route kick removes the dashed ferries, and the orange ones in the middle replace them. After the repair, the tour is 1% shorter, and the clusters are visited in another order.

A few details:

- **Route kicks have their own, higher temperature.** Changing a ferry changes the length a lot. With the normal temperature, hardly any change would ever be accepted.
- **They get at most 60% of the time**, because the islands need attention as well.
- **No ferries, no route kicks.** If the cities are spread evenly, there are no long edges, and all the time goes into local kicks.

On clustered cities, this is the most valuable of all the extra tricks. But it is no silver bullet: on some instances, `solve` still gets [trapped](../performance.md#known-limits) in a poor route.

## Still stuck?

After many kicks, even this gets slow: the tour is so good that nearly every kick makes it worse. You could give `solve` six times as much time and hardly see a difference. But remember what we said about starting again: it throws away everything that was good already. What if we could build many tours and throw away *nothing*? This is what happens with [many tours](many-tours.md), and in fact, `solve` does it *before* the first kick.
