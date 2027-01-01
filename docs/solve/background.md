# Where the ideas come from

The [walkthrough](index.md) shows what `solve` does. This page is about why it does it this way: where the ideas come from, what each of them is worth, and what we tried without success.

## Is this LKH? Is it EAX?

If you know the field, you will ask this first.

**It is not LKH, but it borrows LKH's best idea.** [LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/) by Keld Helsgaun is one of the strongest solvers there are. The prices and the choice of candidates in steps 2 and 3 come from [his paper](https://doi.org/10.1016/S0377-2217(99)00284-2). The local search is simpler than his, and none of his code is used.

**It is EAX in the middle.** Step 6 is edge assembly crossover by [Nagata and Kobayashi](https://doi.org/10.1287/ijoc.1120.0506), with [a few changes](#what-is-different-from-the-eax-paper) that make it work with little time, too. This is our own code as well.

Here is the family tree:

| Part | Where it comes from | What is different here |
|---|---|---|
| Prices from spanning trees | [Held and Karp, 1970](https://doi.org/10.1287/opre.18.6.1138), used in LKH | ordinary spanning trees, built from only a few edges per city |
| Candidates close to the tree | LKH, called *alpha* there | only 5 of them, and 3 chosen by direction |
| Chained edge exchanges | [Lin and Kernighan, 1973](https://doi.org/10.1287/opre.21.2.498) | stops at 4 edges; LKH chains moves of 5 |
| Combining many tours | [Nagata and Kobayashi, 2013](https://doi.org/10.1287/ijoc.1120.0506) | better first tours, as many as the time allows, and a much faster beginning |
| The double bridge kick | Martin, Otto and Felten, 1991 | |
| Kicks that stay local | [Applegate, Cook and Rohe, 2003](https://doi.org/10.1287/ijoc.15.1.82.15157), in the solver linkern | |
| Accepting worse tours | simulated annealing | the time budget decides how generous we are at the start |
| Kicks on long edges only | found while building this solver | |

### What is different from the EAX paper?

The loops, the 30 children, the variety and the blocks follow the paper. These parts are our own:

- **Better first tours.** The paper starts from random orders and repairs them with 2-opt. `solve` starts from greedy tours with slightly wrong distances and uses its local search with up to 4 edges. In our tests, 2-opt was clearly worse from 3,000 cities on.
- **A fast beginning.** The paper starts with single loops right away. `solve` first swaps all good loops at once, so it gets somewhere even with very little time.
- **Giving up early.** If a child is not shorter even *before* its circles are joined, we do not bother joining them, because joining nearly always makes it longer.
- **A time budget.** The paper runs until the tours stop getting better. `solve` adapts the number of tours to your time, and kicks the best one if there is some left.

## What is each trick worth?

The best way to find out what a part does is to **switch it off** and see how much worse the tours get. So that is what we did, with 10,000 cities, 10 seconds and one core. *Uniform* means that the cities are spread evenly at random, and *clustered* that they form groups.

Be aware that this was an earlier version that only kicks, without steps 5 and 6:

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

- **The simple parts do the heavy lifting.** Repairing and kicking bring down the excess from more than 10% to a fraction of a percent. All other tricks fight over what is left.
- **Clusters are the hard case**, and route kicks are the most important trick there.
- **Not every trick pays off everywhere.** On clustered cities, tours were even slightly shorter *without* moves with 4 edges, but this difference is small enough to be luck. Aiming the kicks made no measurable difference.

> Note: Do not take the small numbers too seriously. They are averages over 3 instances with 2 seeds each (11 instances for prices and moves with 4 edges on clustered cities). On clustered cities, single runs differ by up to 1%, so there anything below about 0.2% can be luck.

### What does combining many tours add?

The version before the current one also combined tours, but only if there was enough time, and it had several rules for when to do what. Here is how much longer its tours were. These are averages over seven generated maps with 1,000 to 10,000 cities, on four cores:

| Time per city | Excess of the previous version |
|---|---|
| 0.05 ms | 0.23% |
| 0.1 ms | 0.37% |
| 0.3 ms | 0.22% |
| 1 ms | 0.01% |
| 3 ms | 0.00% |

So it pays off to always combine tours, most of all with little time. With a lot of time, it makes no difference, because the previous version combined tours then as well. (Part of the gain comes from putting the kicks of all cores together.)

## Why a greedy first tour?

There are other ways to build a first tour. You could always go to the **nearest city** that you have not visited yet. Or you could use a [regret heuristic](https://robert-kuebler.de/writing/regret-heuristics/), which inserts the city first that would hurt the most if we waited. Let us compare them:

| First tour | Uniform cities | Clustered cities | Time |
|---|---|---|---|
| Nearest city | 25% | 29 to 32% | 0.1 s |
| Greedy edge matching | 15% | 19 to 20% | **0.03 s** |
| Regret insertion | **8 to 9%** | **7%** | 2.5 s |

The numbers say how much longer the tours are than those of `solve` after 10 seconds, for 10,000 cities and two instances of each kind. All three use plain lengths here. Regret is the clear winner, so why do we not use it?

One reason is time. But the more surprising reason is what happens when the local search starts from these tours:

| First tour | Before the local search | After the local search |
|---|---|---|
| Nearest city | 22 to 28% | 2.4 to 3.0% |
| Greedy edge matching | 13 to 14% | **1.0 to 2.0%** |
| Regret insertion | **7 to 9%** | 3.0 to 4.3% |

The best first tour becomes the worst one! How can that be? We have no proof, but the intuition is:

- **Greedy** makes a few terrible mistakes, and the rest is great. Terrible mistakes are easy to find and to repair.
- **Regret** makes many small mistakes, spread over the whole tour. Everything is a bit off, but only few moves help, so the local search gets stuck early.
- **Nearest city** makes terrible mistakes as well, because it forgets cities and has to come back for them later. It just makes more of them than greedy does.

> Note: The second table is a small test with our [Python model](#about-the-pictures), on three instances with 1,000 uniform cities. It is also a bit unfair, since greedy was allowed to use the prices and the others were not. When we tried several first tours during development, none of them led to consistently better *final* tours. So greedy wins because it is fast and just as good.

## Why kicks, and not just a new start?

Instead of kicking a tour, we could build a completely new one, run the local search, and keep the best of many attempts. The problem is that this **throws away everything** that was good already.

Imagine that your tour consists of 10 regions, and the local search gets each region right with a probability of 50%. If you start again each time, all 10 have to be right **at once**. This happens once in 1,024 attempts. With kicks, you can fix one region after the other and keep those that are right. Then about 20 attempts are enough. Of course, real regions are not independent like this, but you get the idea.

We tried it with our Python model, and gave both methods about the same amount of work. For 200 cities, they were about equal. For 1,000 cities, the tours from kicks were shorter by 0.4%, 0.7% and 1.3% on three instances.

## What did not make it

A few ideas sounded great, but did not survive a test:

- **Plain 2-opt for the many first tours.** It is what the original paper does, but with our time budgets, the tours got longer.
- **Kicking each of the many tours.** Better tours, but no better result.
- **Rules for when to do what.** Earlier versions chose between kicks, many tours, both at once, and cutting large tours into pieces, by the number of cities and the time. A single way for everybody turned out to be simpler *and* better.
- **Moves with 5 edges and more.** They find more improvements, but each kick takes longer. More but dumber kicks won.
- **Cutting several finished tours into parts and combining the best ones.** This was not better than one long run. Swapping loops is.

## About the pictures

The pictures and animations on the pages about the algorithm come from a [small Python model](https://github.com/RobKuebler/dashing-salesman/blob/main/docs/figures/model.py), not from the Rust code. It plays by the same rules, but it is made for a few hundred cities and much easier to read. When it combines tours, a few things are missing: it starts from random orders, and it only knows how to swap one loop at a time. If you want to see most of the algorithm in a single file, start there!
