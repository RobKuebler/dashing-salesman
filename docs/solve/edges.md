# Choosing edges

With 10,000 cities, there are about 50 million edges to choose from, and a tour needs just 10,000 of them. Most of the others are obviously silly: nobody drives from Hamburg directly to Munich if there are thousands of cities in between.

So before we search for a tour, let us throw away the silly edges. The question is: **how do we know which ones are silly?**

## City prices

This is the most surprising trick of all, so let us take it slowly. In one sentence: **we add a made-up fee to each city, which misleads a simple algorithm in just the right way, but does not change which tour is the best.**

### A tree is almost a tour

Finding the shortest tour is hard. Finding the cheapest **spanning tree** is easy: just take the cheapest edges, one after the other, and skip those that close a circle.

The two are close relatives. Remove one edge from a tour, and you get a spanning tree without any branches. So maybe the edges of the cheapest tree are good edges for a tour as well?

Kind of. The problem is that nobody told the tree to look like a tour. In a tour, every city has **exactly two edges**. A tree has dead ends with only one edge, and junctions with three or more.

### A tiny example

Let us look at four cities. H is the hub in the middle:

```{image} ../_static/price-example.svg
:alt: Four cities A, B, C and a hub H. Without prices, the cheapest tree connects A, B and C to H. If each edge at H costs 1 more, the cheapest tree is the path A, B, H, C. Together with the edge from A to C, this is the best tour
```

On the left, everybody wants to be connected to H, because H is close to everybody. The cheapest tree is a star, and H has three edges. That is one too many for a tour.

Now H gets greedy and **charges a fee of 1 for each edge** that touches it. You can see the new costs in the middle: A–H used to cost 2.6, and now it costs 3.6. Suddenly, A finds it cheaper to connect to B for 2.9. The junction is gone, and the tree is a simple path. Close it with the edge from C to A on the right, and you have the best tour!

This fee is the **price** of a city.

### Why are we allowed to do this?

Wait, are we not cheating? We have just changed what the edges cost, so maybe we have also changed which tour is the best. Let us check all three tours that exist here:

| Tour | Real length | With a price of 1 for H |
|---|---|---|
| A–B–H–C–A | **11.1** | **13.1** |
| A–B–C–H–A | 11.3 | 13.3 |
| A–C–B–H–A | 12.2 | 14.2 |

Every tour got more expensive by **exactly 2**. Why? Because every tour enters H once and leaves H once, so it uses two edges there and pays the fee twice. There is no way around it, and no way to pay more. The ranking stays the same, and the best tour is still the best.

Think of a ski resort that charges each visitor 2 € for parking. This is annoying, but it does not help you to decide between two trips that both go there.

A **tree**, on the other hand, does care. It may have one edge at H or three, and pays the fee once or three times. This is the whole trick:

> **Prices change the tree, but not the ranking of the tours.**

So we may choose the prices as we like. Let us choose them such that the cheapest tree looks as much like a tour as possible.

### How do we find good prices?

By trial and error! Start with a price of 0 for each city, and then repeat:

1. Build the cheapest tree with the current prices.
2. If a city has **three or more edges**, it is too popular. **Raise** its price.
3. If a city has **only one edge**, it is not popular enough. **Lower** its price, even below zero. A negative price is a discount: "Come by a second time, and I will pay you!"
4. If a city has two edges, all is well. Leave it alone.

This is just supply and demand. Each city has two places to offer. If there are too many customers, the price goes up, and if there are too few, it goes down. Watch how the colored cities disappear, at least in the end:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/prices.jpg" src="../_static/prices.mp4" aria-label="Animation: with each round the spanning tree gets fewer dead ends and junctions"></video>
```

Do not be surprised that **it gets worse first**: the share of cities with two edges drops from 61% to 22% in the first three rounds. In the beginning, the prices move in large steps, and they overshoot. A city that was too popular is suddenly so expensive that nobody wants to go there, and its neighbours get overrun instead. But the steps get smaller in each round, so the prices settle, and the tree gets better and better.

### Which prices are the best?

There are up to 100 rounds, and each one has its own prices. Which ones should we keep? We could count the cities with two edges, but there is a better measure. For each round, `solve` computes a **score**:

> score = cost of the cheapest tree with prices − twice the sum of all prices.

The second part is exactly what every tour pays in fees. So the score is comparable to the real length of a tour. Let us compare it with the best tour, step by step:

1. Take the best tour, **with prices**. If you remove an edge from it, you get a spanning tree, and this tree costs less than the tour.
2. Our tree is the *cheapest* one with these prices. So it costs at most as much as the tree from step 1, and hence less than the tour with prices.
3. Now subtract twice the sum of all prices on both sides. Our tree becomes the score, and the tour gets its real length back. So the score is **below the length of the best tour**.

Here is the score in each round of the animation, together with the length of the best tour through the same 120 cities:

```{image} ../_static/score.svg
:alt: The score starts at 731, drops to 468, and then rises to 803. The best tour has length 816, and the score always stays below it
:width: 620px
```

The best tour is like a ceiling that the score cannot break through. If the score is far below it, the tree saves a lot by *not* being a tour, with all its junctions and dead ends. If the score comes close to the ceiling, there is not much left to save, so the tree must be nearly as good as a tour. This is why `solve` keeps the prices with the **highest score**.

In this example, this is round 99, and 90% of the cities have two edges there:

```{image} ../_static/trees.svg
:alt: The spanning tree without prices has many dead ends and junctions. With prices, few of them are left
```

**Note:** Step 1 is only true if the removed edge costs more than zero, and with discounts, some edges may not. But we can choose which edge to remove, so we take the most expensive one. It can only cost less than zero if *all* edges of the tour do. This cannot happen as long as the discounts do not outweigh the fees in total, because then the whole tour costs at least its real length. Also, `solve` only looks at a part of all edges to save time. So in rare cases, its score could end up a bit above the ceiling. This does no harm, because `solve` only needs good prices and no proof. If you want a proof, there is a [better way](lower-bound.md).

Can we get all of the cities to have two edges? Not quite, because every tree has at least two dead ends. The best we can hope for is a path through all cities, where only the two ends have a single edge. Then we would nearly have solved the problem. For most instances, however, there are no prices that get us there. But 90% is already a great hint.

### What do the prices look like?

Here are these best prices on the map. The larger the dot, the further the price is from the average:

```{image} ../_static/price-map.svg
:alt: A map of 120 cities with their prices. Lonely cities tend to be cheap, and cities in crowded areas tend to be expensive
:width: 560px
```

**Lonely cities tend to be cheap, and cities in a crowd tend to be expensive.** This makes sense intuitively: nobody wants to go to a lonely city twice, so it has to offer a discount. A city in the middle of a crowd is convenient for everybody, so it can charge more. It is only a tendency, though, and you will find exceptions in the picture.

You can also phrase it like this: a price **makes up for the location** of a city. An edge of length 10 to a lonely city is not a bad edge, because all edges there are long. With a discount of 7, it costs 3. In a crowd, an edge of length 4 may be rather long, and with a fee of 1, it costs 5. So the prices turn the order around, and what is left tells us **how good the edge really is**, no matter where its cities are.

### What do we use them for?

`solve` computes the prices once, at the beginning, and then uses them everywhere:

- to choose the [candidates](#candidates), i.e., the edges that the search may use at all,
- to build the [starting tour](#the-starting-tour), and
- in the [search](local-search.md#never-go-into-debt) itself, to decide which edges to try first and when to give up on an idea.

What they never decide is whether one tour is shorter than another, because there they cancel out. There are up to 100 rounds, and they should take at most a fifth of the time budget.

:::{admonition} For the mathematicians
:class: note

We relax the constraint "every city has two edges" and put it into the objective function with Lagrange multipliers, the prices. The score, i.e., the cost of the cheapest tree minus twice the sum of all prices, is then a **lower bound** for every tour, as long as the prices do not add up to less than zero. (Proof: take a tour with prices and remove its most expensive edge. This edge does not cost less than zero, because the average edge does not. What is left is a tree, so it costs at least as much as the cheapest one.) We need the condition, because adding the same number to all prices leaves the tree as it is, but moves the score. For the same reason, it is harmless: shift the prices until they add up to zero, and you have the same tree and a valid bound.

In the tiny example, the tree without prices costs 6.4, so no tour can be shorter than 6.4. With the price, the tree costs 2.9 + 2.6 + 3.2 = 8.7, and minus the 2 that every tour pays for H, we get 6.7. That is a better bound. The loop above looks for the prices with the highest bound. This is subgradient ascent: the subgradient of the score is simply the number of edges of each city minus 2.

`solve` cheats a little: its trees may only use edges to three neighbours in each of the four quadrants around a city. It also does not care about the condition on the sum. That is much faster, but the score is no valid bound anymore. Here, this is fine since the prices are only a guide. The method `lower_bound` [does it properly](lower-bound.md), and also counts one more edge, which gives a much better bound.

And a detail against zigzagging: each step goes 70% by the last tree and 30% by the one before.
:::

## Candidates

Now each city gets a shortlist of 8 other cities, its **candidates**. From now on, whenever the search looks for a new edge from a city, it only considers those to its candidates. (There is one exception: the edge that [closes a move](local-search.md#more-edges-follow-the-chain) may lead anywhere.) Instead of 9,999 options per city, we only have 8.

### Why not just the nearest ones?

Taking the 8 nearest cities is the obvious idea, and it works well if the cities are spread evenly. But look at the large dot on the left:

```{image} ../_static/candidates.svg
:alt: A city next to a dense cluster. Its 8 nearest cities all lie in the cluster. The 8 candidates also lead away from it
```

It lives at the edge of a cluster, and all of its nearest neighbours are in there. The search would never even consider leaving the cluster from here, although somebody has to! The shortlist on the right is better, as it also contains ways out. Let us see where it comes from.

### Five candidates from the tree

An edge of the cheapest tree is probably good. But what about an edge that is not in the tree? We can ask: **how much would it hurt if we forced it into the tree?**

Adding an edge to a tree closes a circle. To get a tree again, we can throw out the most expensive other edge on this circle. The difference between the two is the damage, and it is called **alpha**.

```{image} ../_static/alpha.svg
:alt: A tree with a new edge of length 2.1. It closes a circle, from which an edge of length 1.8 can be removed, so alpha is 0.3
:width: 520px
```

An alpha of 0 means that the edge fits perfectly. A small alpha means that it *almost* made it into the tree. The intuition is that alpha does not ask "Is this edge short?" but "**Is this edge short, given what else is around?**" An edge of 50 km is terrible within a city, but great if it is the only way out of a valley.

Each city gets the 5 others with the smallest alpha, prices included.

### Three candidates by direction

The remaining 3 places are an insurance in case the tree got something wrong. We look at the two nearest cities in each of the four quadrants (up right, up left, and so on) and take the closest ones that are not on the list yet. This way, a city usually knows somebody in every direction.

## The starting tour

We have good edges, so let us build a tour from them! The simplest approach is a greedy one: go through all candidate edges **from cheap to expensive**, prices included, and take each edge that still fits. An edge does not fit if

- one of its cities has two edges already, or
- it closes a circle that does not contain all cities.

This is called **greedy edge matching**, and it looks like this:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/start.jpg" src="../_static/start.mp4" aria-label="Animation: short pieces appear all over the map and grow together, until a few long edges close the tour"></video>
```

It starts well and ends badly, as greedy algorithms like to do. In the beginning, there are plenty of short edges. In the end, a few loose ends are left all over the map, and none of the candidate edges fits anymore. Then all other edges are allowed as well, again from short to long, until the tour is closed. Those are the long edges that you see at the end.

And that is totally fine. The tour is now great in most places and horrible in a few, and fixing a few horrible places is exactly what the [local search](local-search.md) is good at.

### Why not nearest neighbor or regret?

There are other ways to build a first tour. You could always go to the **nearest city** that you have not visited yet. Or you could use a [regret heuristic](https://robert-kuebler.de/writing/regret-heuristics/), which inserts the city first that would hurt the most if we waited. Let us compare them:

| First tour | Uniform cities | Clustered cities | Time |
|---|---|---|---|
| Nearest city | 25% | 29 to 32% | 0.1 s |
| Greedy edge matching | 15% | 19 to 20% | **0.03 s** |
| Regret insertion | **8 to 9%** | **7%** | 2.5 s |

The numbers say how much longer the tours are than those of `solve` after 10 seconds, for 10,000 cities and two instances of each kind. All three use plain lengths here. (The first tour inside of `solve` is also a greedy one, but with prices, which makes it better: it is [about 12% and 17% too long](index.md#which-methods-are-used).) Regret is the clear winner, so why do we not use it?

One reason is **time**. In 2.5 seconds, `solve` can do about 40,000 kicks. But the more surprising reason is what happens when the local search starts from these tours:

| First tour | Before the local search | After the local search |
|---|---|---|
| Nearest city | 22 to 28% | 2.4 to 3.0% |
| Greedy edge matching | 13 to 14% | **1.0 to 2.0%** |
| Regret insertion | **7 to 9%** | 3.0 to 4.3% |

The best first tour becomes the worst one! How can that be? We have no proof, but the intuition is:

- **Greedy** makes a few terrible mistakes, and the rest is great. Terrible mistakes are easy to find and to repair.
- **Regret** makes many small mistakes, spread over the whole tour. Everything is a bit off, but there are only few moves that help, so the local search gets stuck early.
- **Nearest city** makes terrible mistakes as well, because it forgets cities and has to come back for them later. It just makes more of them than greedy does.

**Note:** The second table is a small test with our Python model, on three instances with 1,000 uniform cities, again compared to the tours of `solve`. It is also a bit unfair, since greedy was allowed to use the prices and the others were not. And in the end, the kicks repair most of the differences: when we tried several first tours during development, none of them led to consistently better *final* tours. So greedy wins because it is fast and just as good.
