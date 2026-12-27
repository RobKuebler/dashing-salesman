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

This is just supply and demand. Each city has two places to offer. If there are too many customers, the price goes up, and if there are too few, it goes down. In the beginning, the prices move a lot, and later only a tiny bit. Watch how the colored cities disappear:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/prices.jpg" src="../_static/prices.mp4" aria-label="Animation: with each round the spanning tree gets fewer dead ends and junctions"></video>
```

In this example, the share of cities with two edges goes from 61% to 90%:

```{image} ../_static/trees.svg
:alt: The spanning tree without prices has many dead ends and junctions. With prices, few of them are left
```

Why not 100%? Then the tree would be a path through all cities, and we would nearly have solved the problem. For most instances, there are no prices that get us all the way there. But 90% is already a great hint.

### What do the prices look like?

Here are the final prices of the cities in the animation. The larger the dot, the further the price is from the average:

```{image} ../_static/price-map.svg
:alt: A map of 120 cities with their prices. Lonely cities tend to be cheap, and cities in crowded areas tend to be expensive
:width: 560px
```

**Lonely cities tend to be cheap, and cities in a crowd tend to be expensive.** This makes sense intuitively: nobody wants to go to a lonely city twice, so it has to offer a discount. A city in the middle of a crowd is convenient for everybody, so it can charge more. It is only a tendency, though, and you will find exceptions in the picture.

You can also phrase it like this: a price says how much of the cost of an edge is just due to *where the city is*. An edge of length 10 to a lonely city is not a bad edge, because all edges there are long. The discount corrects for this, and what is left tells us **how good the edge really is.**

### What do we use them for?

`solve` computes the prices once, at the beginning, and then uses them everywhere:

- to choose the [candidates](#candidates), i.e., the edges that the search may use at all,
- to build the [starting tour](#the-starting-tour), and
- in the [search](local-search.md#never-go-into-debt) itself, to decide which edges to try first and when to give up on an idea.

What they never decide is whether one tour is shorter than another, because there they cancel out. There are up to 100 rounds, and they should take at most a fifth of the time budget.

:::{admonition} For the mathematicians
:class: note

We relax the constraint "every city has two edges" and put it into the objective function with Lagrange multipliers, the prices. The cost of the cheapest tree minus twice the sum of all prices is then a **lower bound** for every tour.

In the tiny example, the tree without prices costs 6.4, so no tour can be shorter than 6.4. With the price, the tree costs 2.9 + 2.6 + 3.2 = 8.7, and minus the 2 that every tour pays for H, we get 6.7. That is a better bound. The loop above maximizes it with subgradient ascent, and the subgradient is simply the number of edges of each city minus 2.

`solve` cheats a little: its trees may only use edges to three neighbours in each of the four quadrants around a city. That is much faster, but the result is no valid bound anymore. Here, this is fine since the prices are only a guide. The method `lower_bound` does it properly.

And a detail against zigzagging: each step goes 70% by the last tree and 30% by the one before.
:::

## Candidates

Now each city gets a shortlist of 8 other cities, its **candidates**. From now on, the search only adds edges that lead from a city to one of its candidates. Instead of 9,999 options per city, we only have 8.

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

It starts well and ends badly, as greedy algorithms like to do. In the beginning, there are plenty of short edges. In the end, a few loose ends are left all over the map, and somebody has to connect them, whatever it costs.

And that is totally fine. The tour is now great in most places and horrible in a few, and fixing a few horrible places is exactly what the [local search](local-search.md) is good at.
