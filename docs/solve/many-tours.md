# Many tours

So far, `solve` was a loner: it had a single tour and kicked it around until the time was up. (With several cores, there are several loners.) But if there is enough time, it does something smarter. It raises **a whole population of tours and lets them have children.**

This is called **edge assembly crossover**, or **EAX** for short, and was invented by [Nagata and Kobayashi](https://doi.org/10.1287/ijoc.1120.0506). It is one of the best ideas for the traveling salesman problem that anybody has had so far. And the core of it fits into a picture with eight cities.

## The idea

### Two tours know more than one

Give the same map to two friends, and let each of them draw a good tour. They have not talked to each other. Then put the two drawings on top of each other:

- In most places, **they agree**. Both had good reasons to go there, so these edges are probably right.
- In a few places, **they differ**. At least one of them has made a mistake there, but we do not know who.

Is that really true? We can test it. We took 100 random cities, computed the best tour with a proof, and compared 30 tours after the [local search](local-search.md) with it, always two at a time. This is what came out for five such maps:

| | Share of the edges of a tour | How many of them are in the best tour |
|---|---|---|
| Edges that both tours have | 82 to 87% | **90 to 97%** |
| Edges that only one of them has | 13 to 18% | 46 to 48% |

So if two tours agree, they are nearly always right. If they do not, you can just as well flip a coin. This tells us where to spend our time: **leave the common edges alone, and only play with the differences.**

A kick knows nothing about this. It breaks edges anywhere, including those that all good tours have in common.

### Take the best of both

Here are two tours through eight cities. Both have made one mistake, but at different places:

```{image} ../_static/best-of-both.svg
:alt: Two tours through the cities A to H, both of length 25.2. The first crosses itself on the left, the second on the right. Their differences form two separate loops. Swapping the left loop in parent 1 gives the best tour, of length 21.6. Swapping the right loop gives a tour with both mistakes, of length 28.8
```

Look at the third picture. The colored edges are those in which the two differ, and they fall apart into **two separate loops**, one on the left and one on the right. Each loop is an independent question: "Shall we do it like parent 1 here, or like parent 2?"

So let us start with parent 1 and swap **one loop** at a time, which means: take out its blue edges, put in its orange ones. With the left loop, we repair the mistake, and the child is better than both of its parents. With the right loop, we copy the mistake of parent 2 on top of our own. Bad idea, so we throw this child away.

That is the whole trick. The rest is making it work for thousands of cities.

## How to make a child

### Step 1: find the loops

In the example, the loops were easy to see. In general, you find them by walking:

1. Start at a city where the parents differ, and leave it over a **blue** edge, i.e., one that only parent 1 has.
2. Go on over an **orange** edge, i.e., one that only parent 2 has.
3. Then blue again, then orange, and so on. If there are two edges to choose from, flip a coin.
4. As soon as you have closed a loop in which the colors take turns all the way around, cut it off and put it aside. Go on until no edge is left.

In the example, the left loop is E–G (blue), G–H (orange), H–F (blue), F–E (orange). In the papers, such a loop is called an **AB-cycle**, because the edges of parents A and B take turns.

Can we get stuck on the way? No! Every city has two edges in each of the tours. If we ignore the common edges, it has as many blue ones left as orange ones. So whenever we arrive over a blue edge, there is an orange one to leave.

### Step 2: swap one of them

Now take the blue edges of a loop out of parent 1, and put the orange ones in. Since the colors take turns, each city of the loop **loses a blue edge and gets an orange one**. So every city still has exactly two edges. This is why the detour with the loops is worth it: if we just mixed edges of both parents at random, some cities would end up with one edge, and others with three.

### Step 3: join the circles

Two edges at each city are necessary for a tour, but they are not enough. We know this from the [half-finished double bridge](kicks.md#the-double-bridge): there can be **several separate circles**.

No problem, we just join them. Take the smallest circle, remove one edge from it and one from another circle, and connect the four loose ends the other way. There are many ways to do this, so take the cheapest one. Only edges to [candidates](edges.md#candidates) are considered. Repeat this until there is one tour left.

Here are all three steps in slow motion:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/birth.jpg" src="../_static/birth.mp4" aria-label="Animation: two tours through 60 cities are put on top of each other. A walk that takes turns between blue and orange edges finds a loop. Swapping it leaves two circles, which are joined with two new edges. The child is shorter than both parents"></video>
```

The child is shorter than both parents. And except for the two violet edges, it consists only of edges that have already proven themselves in one of the two tours.

**Note:** Does this remind you of evolution? It should. Methods like this are called **genetic algorithms**. They have a mixed reputation, because it is often unclear how to combine two solutions such that the child inherits something useful. Edge assembly crossover works so well because it has a very good answer to exactly this question.

## A whole population

One pair of parents is not enough, because their child can only be as good as what the two know. So `solve` goes big:

1. **Raise a population.** Start from up to 300 random orders and improve each of them with the local search. No kicks here, this has to be fast. (The greedy tour from [step 4](index.md#the-steps) may join as well.)
2. **Form pairs.** Put all tours in a circle in random order. Each one is combined with the next.
3. **Have children.** Each pair gets up to 30, each of them with another loop.
4. **Choose one.** The best child replaces its *first* parent, but only if it is shorter. Then go to step 2. One such round is called a **generation**.

Why the first parent, and not the longer one? Because the child is nearly the same tour as the first parent, just with one loop swapped. If it replaced the second one, we would have the first one nearly twice, and everything that only the second one knew would be lost.

Let us watch 30 tours through 200 cities. All of them are drawn on top of each other. Blue edges are in all tours, orange ones only in some, and the paler they are, the fewer:

```{raw} html
<video class="wide" controls loop muted playsinline preload="metadata" poster="../_static/population.jpg" src="../_static/population.mp4" aria-label="Animation: thirty tours on top of each other. At first, most edges are orange, so only some of the tours have them. From generation to generation, more of them turn blue, and the average and the best tour get shorter"></video>
```

In the beginning, it is a mess. But then good edges spread, bad ones die out, and the tours **agree on more and more of the map**. After a few generations, the *average* tour is better than the best one was at the start. And here is the best part: *all* 200 edges of the final tour were already there at the start, just never in the same tour! (We checked this on two more maps, and it was the same there.)

### Random starts, on purpose

Did we not say that a [greedy start](edges.md#why-not-nearest-neighbor-or-regret) is much better than a random one? Yes, for a single tour. But 300 greedy tours would all be the same, and if parents do not differ, there are no loops and no children. Here, **variety is worth more than quality**. With random starts and thousands of cities, two tours have about 75% of their edges in common, which leaves plenty to play with.

### Do not become boring too fast

Variety is the fuel of the whole thing, and each generation burns some of it. If we always took the shortest child, one lucky tour would quickly spread its edges everywhere, also its bad ones. Soon all tours would be the same, and nothing would happen anymore.

So a child does not only have a benefit, but also a price: the benefit is **how much shorter** it is than its parent, and the price is **how much variety** we lose. `solve` takes the child with the most benefit per price.

**Example:** two children compete.

- Child 1 is 5 km shorter, but it throws out an edge that *no other tour* has. This edge would be gone forever.
- Child 2 is only 4 km shorter, but it throws out an edge that half of the tours have. Nobody will miss it.

Then child 2 often wins, although it is the longer one. (Variety is measured as the **entropy** of the edges, i.e., −*p* · log *p*, summed up over all edges, where *p* is the share of the tours that have the edge.)

### When single loops are not enough

After a while, no single loop helps anymore. There are still better tours, but to get there, you would have to swap several loops **at once**. This is the same trap as [with 2-opt](local-search.md#two-edges-untangle-the-tour), just on a higher level.

So there is a **second stage**, which starts when the best tour has not improved for at least 50 generations. Now a child gets a whole **block** of loops that touch each other. But not just any block! If we swap loops all over the place, we get many small circles, and joining them is expensive.

The trick is to look at the **borders**, the cities where an edge of parent 1 meets an edge of parent 2. Each separate circle needs at least two of them. So few borders mean few circles. `solve` starts with one large loop and some of its neighbors, and then adds and drops single loops to get as few borders as possible. You can think of it as taking over one connected region from parent 2, instead of many crumbs.

When that does not help anymore either and there is time left, `solve` keeps the best tour, raises new ones, and starts all over again.

## When does `solve` do this?

It decides on its own, there is nothing to switch on. It only depends on the number of cities and your time budget:

| Input | Up to | At least | For example |
|---|---|---|---|
| Coordinates | 10,000 cities | 3 ms per city | 3 s for 1,000 cities |
| Coordinates, more than one core | 31,623 cities | 3 ms per city | 60 s for 20,000 cities |
| Coordinates, more than one core, [with a safety net](#a-safety-net) | 10,000 cities | 0.4 ms per city | 0.4 s for 1,000 cities |
| Symmetric matrix | 1,500 cities | 3 ms per city | 3 s for 1,000 cities |
| Asymmetric matrix | 1,500 cities | 5 ms per city | 5 s for 1,000 cities |

In all other cases, it [kicks](kicks.md) a single tour, or [one per core](variants.md#several-cores). (With up to 14 cities, it does [neither](variants.md#up-to-14-cities).)

**A tip:** if you have 1,000 cities, a single core and a budget of 2 seconds, consider making it 3.

### Why not always?

Because raising a population takes time. A single tour gets better from the first kick on. A population first needs dozens of tours, and then dozens of generations until they agree. If the time runs out before that, you have many mediocre tours instead of a good one.

How bad is that? With 2,000 cities and random costs in a matrix, the tours of an early test version were **2 to 6% longer** than with kicks. And when we tried 1 ms per city instead of 3, `solve` sometimes missed the best way to connect a few tiny clusters that are far apart, by up to 8%. Hence the limits.

The number of tours depends on the time as well: one for each 50 microseconds per city, but at least 20 and at most 300. For 1,000 cities and 3 seconds, that makes about 60 tours. And raising them may take at most half of the time.

### Why not both?

Kicks *or* many tours: `solve` decides once, right after the first local search, and then each core sticks to it. The two share the local search, which repairs the tour after a kick and also raises the tours of a population. But a population never gets kicked. Why not? Because the two want different things:

- **Kicks want all the time for a single tour.** The [temperature](kicks.md#keep-or-undo) falls slowly over the whole time budget. With only a part of the time, there is less to explore.
- **A population wants many different tours, and quickly.** Kicking each of them would make them better, but there would be fewer of them in the same time.

This is only the intuition, we have not measured kicking the tours of a population. But there is not much left to gain, as you will see in a moment.

With several cores, *different* cores can do different things, and that is a good idea if time is short. More on this [below](#a-safety-net).

There is one exception: asymmetric matrices that look nearly symmetric. There, two searches [compete](variants.md#asymmetric-matrices) first, and they do so with kicks. If there is enough time, the winner then continues with many tours.

### What is it worth?

This is how far the tours were above the best ones we found, on one core and on average over nine instances per size (uniform, clustered, and similar to circuit boards):

| Cities | Time | Kicks | Many tours |
|---|---|---|---|
| 3,000 | 10 s | 0.050% | **0.027%** |
| 3,000 | 20 s | 0.053% | **0.009%** |
| 3,000 | 60 s | 0.050% | **0.002%** |
| 10,000 | 30 s | 0.185% | **0.061%** |
| 10,000 | 60 s | 0.082% | **0.007%** |
| 10,000 | 300 s | 0.043% | **0.001%** |

Look at the kicks with 3,000 cities: they are *stuck*. Six times as much time gives nothing. The population does make use of the time.

But let us be honest: we are fighting over hundredths of a percent here. If your distances are only estimates, you will never notice. The gain is largest where kicks struggle, for example up to 5% for matrices with random costs. For round trips with up to 100 cities, there was no difference at all.

**Note:** These numbers come from a prototype, with one run per instance, and an older second stage. "The best ones we found" are our own tours again, so they look a bit too good. The [performance page](../performance.md) compares `solve` with the shortest known tours.

## Paths and one-way streets

Crossover takes edges out and puts others in, and it does not care about directions. Does it still work if there are rules about that?

**Paths** are easy. They become round trips with a [rope or a dummy city](variants.md#paths). All tours contain the rope, so it is a common edge and never part of a loop. We just have to make sure that we do not cut it when we join circles.

**Asymmetric matrices** are harder. There, a tour has a direction, and a blue piece may run the other way than an orange one. The solution is a beautiful trick: **cut every city into two halves**, one where you enter and one where you leave, and tie them together with a rope.

```{image} ../_static/halves.svg
:alt: On the left, a tour with arrows from A to B to C to D and back to A. On the right, each city consists of an entering and a leaving half with a rope between them, and the edges between the cities have no direction anymore
```

Edges only exist between a leaving half and an entering half, and going from A to B now means using the edge between "A, leaving" and "B, entering". Going from B to A is a *different* edge, so it can have a different cost. And no edge needs an arrow anymore!

If you walk along such a tour, you go: enter, rope, leave, enter, rope, leave, and so on. So all arcs automatically point in the same direction. We have twice as many cities now, but they are symmetric, and the crossover from above works without changing anything.

## Several cores

A population is easy to share: every core raises its own tours, and later takes the next pair whenever it is free. To keep the cores out of each other's way, all of them look at the tours **from the start of the generation**. The children only take their places when everybody is done.

`solve` always does this if it may use more than one core. Do not expect too much for small instances: up to 3,000 cities, one core is already so good that four of them made the tours at most 0.01% shorter in our tests.

### A safety net

What if there is less than 3 ms per city? Then combining is a gamble. Usually, it still gives much better tours than kicks. But if the cities form tiny clusters that are far apart, a population that was raised in a hurry may agree on a poor order of the clusters. In our tests, one core that combined 2,000 such cities within 1 or 2 seconds did that in 3 of 16 runs.

With several cores, we do not have to choose. **One core plays it safe and [kicks](kicks.md) a single tour, all others combine, and the better result wins.** `solve` does this from 0.4 ms per city on. With even less time, there is not enough left to raise a population, and every core kicks its own tour.

## What is different from the paper?

The loops, the 30 children, the variety and the second stage follow the paper. These parts are our own:

- **Better first tours.** The paper uses 2-opt, `solve` its local search with up to 4 edges. In our tests, 2-opt was clearly worse from 3,000 cities on.
- **Giving up early.** If a child is not shorter even *before* its circles are joined, we do not bother joining them, because joining nearly always makes it longer.
- **A time budget.** The paper runs until the tours stop getting better. `solve` adapts the number of tours to your time, and starts again if there is some left.
