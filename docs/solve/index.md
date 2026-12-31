# How `solve` works

You give `solve` 10,000 cities and ten seconds, and it gives you a tour that is usually well below 1% longer than the best one anybody could find. How does it do that? There are more possible tours than atoms in the universe, so trying them all is out of the question.

On these pages, we open the box and look at each trick. You should know what a graph and a spanning tree are. You do not need to know anything about the traveling salesman problem. For each part, we start with the **intuition**, even where it is not 100% correct. Where it is not, the text says so.

## The idea in one minute

Imagine that you plan a long trip on a paper map. You would probably do it like this:

1. **Draw some tour** that looks reasonable.
2. **Fix the obvious mistakes**, such as places where the tour crosses itself.
3. When you cannot find any more mistakes, **mess up a small area on purpose**, fix it again, and see if you like the result better. If not, go back.

Then you repeat step 3 until you run out of time. The technical name is **iterated local search**.

```{image} ../_static/pipeline.svg
:alt: Four pictures of the same 200 cities: no tour, the greedy start with some long detours, the tour after the local search, and the shorter one after 600 kicks
```

There is an even better trick, though: **ask a few hundred friends to draw a tour as well, and combine the best parts of all of them.** This is a **genetic algorithm**. `solve` does this first, and then messes up small areas of the combined tour for the rest of the time.

So far, so easy. The devil is in the details: which mistakes do you look for, where do you mess things up, when do you go back, and how on earth do you combine two tours?

## Which methods are used?

Here is the short answer, for a round trip given as coordinates:

1. **A greedy start.** Take the cheapest edges first, as long as they fit into a tour.
2. **A local search, like 2-opt, but bigger.** The well-known 2-opt exchanges 2 edges at a time. `solve` exchanges **2, 3 or 4 edges** in one move. It does not try all combinations, but follows a chain: remove an edge, add a new one at the loose end, remove the next one, and so on, until closing the tour makes it shorter. This is the idea of **Lin and Kernighan**, stopped at 4 edges.
3. **Many tours, combined.** Steps 1 and 2 are repeated with slightly wrong distances, so each time another tour comes out. This goes on for a third of the time, but for at most 300 tours. Then `solve` combines two at a time by swapping some of the edges in which they differ, until all tours are alike. This is **edge assembly crossover** (EAX).
4. **Kicks for the rest of the time.** Break a small area, repair it with the local search, and keep the result or undo it. Slightly worse tours are sometimes kept as well, but less and less often towards the end. If the cities form clusters, there are also **route kicks**, which only change the long edges between the clusters.

There are no other cases. A small map and a large one, a matrix, a path, one core or eight: it is always these four steps. If there is little time, there are fewer tours to combine, and if there is a lot, there are more kicks.

The last two steps are not just the icing on the cake. This is how far the tours were above the best ones we found, with 10,000 cities, 10 seconds and one core ([how do we know that?](lower-bound.md#gap-or-excess)):

| | Uniform cities | Clustered cities |
|---|---|---|
| Greedy start only | 11.7% | 16.8% |
| Greedy start and local search | 1.3% | 3.9% |
| Greedy start, local search and kicks, without combining tours | 0.13% | 0.38% |

*Uniform* means that the cities are spread evenly at random, and *clustered* that they form groups. What combining adds is [on its own page](many-tours.md#what-is-it-worth).

**Note:** Use this table to compare its rows, not to judge how good `solve` is. We made up these instances ourselves and compared with the best tour of our own runs of up to one minute. The [performance page](../performance.md) has the numbers to trust.

## The steps

Now in more detail. This is everything that happens, including the preparation:

```{image} ../_static/flow.svg
:alt: Seven steps follow each other: renumber the cities, prices, candidates, greedy tour and local search, more tours made the same way, combine them, and kick the result until the time is up
```

| Step | What it does | The intuition |
|---|---|---|
| 1 | [Renumber the cities](variants.md#close-cities-get-close-numbers) | neighbours on the map should be neighbours in memory |
| 2 | Give each city a [price](edges.md#city-prices) | bribe a spanning tree until it looks like a tour |
| 3 | Pick 8 [candidates](edges.md#candidates) per city | nobody drives from Hamburg directly to Munich if there are cities in between |
| 4 | Build a [first tour](edges.md#the-starting-tour) and run the [local search](local-search.md) | take the cheapest edges first, then exchange up to 4 edges as long as that helps |
| 5 | Make [more tours](many-tours.md#a-whole-population) the same way, with slightly wrong distances | everybody draws the map a bit differently |
| 6 | [Combine](many-tours.md) them until they are all alike | where good tours agree, they are probably right |
| 7 | [Kick](kicks.md), repair, keep or undo, until the time is up | a little chaos gets you out of a dead end |

Steps 1 to 4 run on one core, and the others on [all of them](variants.md#several-cores).

### Why do we need steps 1 to 3?

Steps 4 to 7 are the ones that build and improve the tour. In principle, they would work on their own. Steps 1 to 3 are **preparation**: they do not touch any tour, but they make the later steps much faster and a bit smarter. It is easiest to see this backwards:

- **Step 3 (candidates) makes the search fast.** The local search asks the same question all the time: "Where could I go from this city instead?" With 10,000 cities, there are 9,999 answers, and nearly all of them are silly. With a shortlist, there are only 8. And if a kick takes less time, we can do more of them.
- **Step 2 (prices) makes the shortlist good.** What is not on the list is hardly ever tried, so a bad list hurts. The simplest list would be the 8 nearest cities, but being near is not the same as being useful in a tour. The prices give us a better idea of which edges belong in a good tour.
- **Step 1 (renumbering) makes everything faster.** It changes nothing about the result of a step, only where the cities are stored in memory. The processor then has to wait less for its data.

In short: 1 is for speed, 2 is mainly there for 3, and 3 is there for all the others. How much is it worth? Without prices, tours got [about 0.1% longer](#what-is-each-trick-worth), and in an early test version (the *prototype*), renumbering gave about 40% more kicks. We have not measured the search without any shortlist.

### How long does it take?

For 10,000 cities, steps 1 to 4 take about half a second. Step 5 takes a third of what is left, or less if there are 300 tours before. Step 6 ends when the tours are alike, and step 7 gets the rest. If the time is up earlier, `solve` returns the best tour so far.

Matrices, one-way costs, paths and several cores [change some of the steps](variants.md).

## Is this LKH? Is it EAX?

If you know the field, you will ask this first.

**It is not LKH, but it borrows LKH's best idea.** [LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/) by Keld Helsgaun is one of the strongest solvers there are. The prices and the choice of candidates in steps 2 and 3 come from [his paper](https://doi.org/10.1016/S0377-2217(99)00284-2). The local search is simpler than his, and none of his code is used.

**It is EAX in the middle.** Step 6 is [edge assembly crossover](many-tours.md) by [Nagata and Kobayashi](https://doi.org/10.1287/ijoc.1120.0506), with [a few changes](many-tours.md#what-is-different-from-the-paper) that make it work with little time, too. We have written it ourselves as well.

Here is the family tree:

| Part | Where it comes from | What is different here |
|---|---|---|
| Prices from spanning trees | [Held and Karp, 1970](https://doi.org/10.1287/opre.18.6.1138), used in LKH | ordinary spanning trees, built from only a few edges per city |
| Candidates close to the tree | LKH, called *alpha* there | only 5 of them, and 3 chosen by direction |
| Chained edge exchanges | [Lin and Kernighan, 1973](https://doi.org/10.1287/opre.21.2.498) | stops at 4 edges; LKH chains moves of 5 |
| The double bridge kick | Martin, Otto and Felten, 1991 | |
| Kicks that stay local | [Applegate, Cook and Rohe, 2003](https://doi.org/10.1287/ijoc.15.1.82.15157), in the solver linkern | |
| [Accepting worse tours](kicks.md#keep-or-undo) | simulated annealing | the time budget decides how generous we are at the start |
| Kicks on long edges only | found while building this solver | [route kicks](kicks.md#route-kicks) |
| [Combining many tours](many-tours.md) | [Nagata and Kobayashi, 2013](https://doi.org/10.1287/ijoc.1120.0506) | better first tours, as many as the time allows, and a much faster beginning |

## What is each trick worth?

The best way to find out what a part does is to **switch it off** and see how much worse the tours get. So that is what we did, with 10,000 cities, 10 seconds and one core. This was a version that only kicks, without steps 5 and 6. What combining many tours adds is [on its own page](many-tours.md#what-is-it-worth).

| Without ... | Uniform cities | Clustered cities |
|---|---|---|
| local search and kicks, so only the first tour | +11.6% | +16.4% |
| kicks | +1.2% | +3.5% |
| moves with 3 and 4 edges, so only 2 | +0.32% | +0.24% |
| moves with 4 edges, so at most 3 | +0.03% | −0.10% |
| prices | +0.11% | +0.08% |
| route kicks | 0.00% | +0.54% |
| accepting worse tours | +0.03% | +0.19% |
| aiming kicks at bad places | 0.00% | −0.06% |

Read it like this: without kicks, tours through uniform cities were 1.2% longer than those with all of the tricks.

What can we learn from this?

- **The simple loop does the heavy lifting.** Improving and kicking bring down the excess from more than 10% to a fraction of a percent. All other tricks fight over what is left.
- **Clusters are the hard case**, and route kicks are the most important trick there.
- **Not every trick pays off everywhere.** On these clustered instances, tours were even slightly shorter *without* moves with 4 edges, but this difference is small enough to be luck. We can only say that they did not help there. Aiming the kicks made no measurable difference.

**Note:** Do not take the small numbers too seriously. They are averages over 3 instances with 2 seeds each (11 instances for prices and moves with 4 edges on clustered cities). On clustered cities, single runs differ by up to 1%, so there anything below about 0.2% can be luck.

## What did not make it

A few ideas sounded great, but did not survive a test with a prototype:

- **Plain 2-opt for the first tours of a population.** It is what the original paper does, but with our time budgets, the tours got longer.
- **Kicking each tour of the population.** Better tours, but no better result.
- **Rules for when to do what.** Earlier versions chose between kicks, many tours, both at once, and cutting large tours into pieces, by the number of cities and the time. A single way for everybody turned out to be shorter *and* better.
- **Moves with 5 edges and more.** They find more improvements, but each kick takes longer. More but dumber kicks won.
- **Cutting several finished tours into parts and combining the best ones.** This was not better than one long run. [Swapping loops](many-tours.md) is.

## About the pictures

All pictures and animations come from a [small Python model](https://github.com/RobKuebler/dashing-salesman/blob/main/docs/figures/model.py), not from the Rust code. It plays by the same rules, but it is made for a few hundred cities and much easier to read. When it combines tours, a few things are missing: it starts from random orders, and it only knows how to swap one loop at a time. If you want to see the whole algorithm in a single file, start there!

```{toctree}
:hidden:

edges
local-search
kicks
many-tours
variants
lower-bound
```
