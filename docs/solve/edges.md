# Choosing edges

With 10,000 cities, there are about 50 million edges to choose from, and a tour needs just 10,000 of them. Most of the others are obviously silly: nobody drives from Hamburg directly to Munich if there are thousands of cities in between.

So before we search for a tour, let us throw away the silly edges. The question is: **how do we know which ones are silly?**

## City prices

### A tree is almost a tour

Finding the shortest tour is hard. Finding the cheapest **spanning tree** is easy: just take the cheapest edges, one after the other, and skip those that close a circle.

The two are close relatives. Remove one edge from a tour, and you get a spanning tree without any branches. So maybe the edges of the cheapest tree are good edges for a tour as well?

Kind of. The problem is that nobody told the tree to look like a tour. In a tour, every city has **exactly two edges**. A tree has dead ends with only one edge, and junctions with three or more.

### Bribe the tree

We cannot forbid junctions, because then the problem becomes hard again. But we can make them **expensive**. Let us give each city a price that you have to pay for every edge that touches it.

- If a city has **too many** edges, raise its price. The tree will look for a way around it.
- If a city is a **dead end**, lower its price, even below zero. Now the tree gets a discount for coming by a second time.

Then build the cheapest tree again, adjust the prices again, and so on. In the beginning, the prices move a lot, and later only a tiny bit. Watch how the colored cities disappear:

```{raw} html
<video controls loop muted playsinline preload="metadata" poster="../_static/prices.jpg" src="../_static/prices.mp4" aria-label="Animation: with each round the spanning tree gets fewer dead ends and junctions"></video>
```

But wait, are we not changing the problem if we change what the edges cost? This is the beautiful part: **the tours do not care.** Every tour visits each city once, so it has two edges there and pays the price exactly twice. A price of 5 makes *all* tours more expensive by 10, and the shortest tour is still the shortest one.

So the prices change the tree, but not the solution. In this example, the share of cities with two edges goes from 61% to 90%:

```{image} ../_static/trees.svg
:alt: The spanning tree without prices has many dead ends and junctions. With prices, few of them are left
```

There are up to 100 such rounds, and they should take at most a fifth of the time budget.

:::{admonition} For the mathematicians
:class: note

We relax the constraint "every city has two edges" and put it into the objective function with Lagrange multipliers, the prices. The cost of the cheapest tree minus twice the sum of all prices is then a lower bound for every tour. The loop maximizes this bound with subgradient ascent, and the subgradient is simply the degree of each city minus 2.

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
