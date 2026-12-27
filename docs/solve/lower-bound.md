# How good is a tour?

`solve` gives you a tour of length 7,872. Is that good? If the best tour has length 7,870, it is great. If it has length 5,000, it is terrible. But we do not know the best tour, otherwise we would not need `solve`. So how can we claim on these pages that a tour is *0.13% too long*?

There are two answers. One is a proof, and the other one is an educated guess. Let us look at both.

## The idea: squeeze it from both sides

Assume that you want to know the height of a tower, but you cannot measure it. If somebody proves to you that it is at least 98 m and at most 100 m high, you know it quite well already.

We can do the same with the length of the best tour:

- **From above:** any tour will do. The best tour is at most as long as the one that we have.
- **From below:** we need a number that **no tour can beat**. This is called a **lower bound**.

```{image} ../_static/bounds.svg
:alt: A number line for 100 cities. The lower bound is 7,836, the best tour 7,872, and the tour of the nearest city heuristic 10,133. The best tour must be between the bound and any tour
```

The best tour is somewhere in between. The distance between a tour and the lower bound, in percent of the bound, is called the **gap**. If the gap is 1%, our tour is **at most** 1% longer than the best one, and we know that without knowing the best one!

In the picture, there are 100 cities. The [nearest city](edges.md#why-not-nearest-neighbor-or-regret) heuristic gives a tour of length 10,133, and the lower bound is 7,836. So this tour is at most 29.3% too long. The tour from `solve` has length 7,872, so it is at most 0.5% too long. In fact, it is the best tour, but the bound alone cannot tell us that.

## How can we know that no tour is shorter?

A tour of length 7,872 is easy to check: add up its edges. But how can we say something about *all* tours, including the ones that nobody has ever seen?

The trick is to find something that **every tour contains**, and that is easy to minimize. We have already met it: a [spanning tree](edges.md#a-tree-is-almost-a-tour).

### Step 1: take a tour apart

Take any tour and remove its **longest edge**. What is left is a path through all cities, and a path is a spanning tree. So we have

> length of the tour = a spanning tree + the longest edge of the tour.

Now we make both parts as small as they can possibly be:

- **The tree** costs at least as much as the **cheapest** spanning tree. And that one is easy to compute.
- **The longest edge** cannot be arbitrarily short. The tour needs *two* edges at each city, so the longer of these two is at least as long as the **second shortest edge** of that city. This is true for each city, so also for the one where the second shortest edge is the longest. Think of the loneliest city on the map: the tour has to get there *and* away again.

Add up both numbers, and you have a lower bound. We have never looked at a single tour, but we know something about all of them.

**Example:** let us take the four cities from [before](edges.md#a-tiny-example) again. The cheapest tree is the star, and it costs 1.6 + 2.2 + 2.6 = 6.4. The second shortest edges are 2.9 for A, 2.9 for B, 3.6 for C and 2.2 for H. The largest of them is 3.6. So no tour is shorter than 6.4 + 3.6 = **10.0**. The best tour has length 11.1, so this is not bad, but we can do better.

### Step 2: use prices

Here come the [prices](edges.md#city-prices) again! Remember that they make all tours more expensive by the same amount, namely twice the sum of all prices. So we may do step 1 **with prices** and subtract this amount in the end. Whatever prices we choose, the result is a valid lower bound. We can just try many of them and keep the highest result.

For the tiny example, this looks like this:

| Prices | Cheapest tree | + largest second edge | − twice the prices | = lower bound |
|---|---|---|---|---|
| none | 6.4 | 3.6 | 0 | 10.0 |
| H: 1 | 8.7 | 3.6 | 2 | 10.3 |
| H: 1, C: −0.8 | 7.9 | 3.6 | 0.4 | **11.1** |

Look at the last row. There is a tour of length 11.1, and **no tour can be shorter than 11.1**. So the tour is optimal, and we have proven it without checking the other tours. This is the best that can happen: we have squeezed the best tour from both sides until there was no space left.

If you want to check it: with these prices, A–B costs 2.9, A–C 3.6, A–H 3.6, B–C 2.8, B–H 2.6 and C–H 2.4.

What do the prices do here? Call the cheapest tree plus the largest second edge the **pretender**: it has as many edges as a tour, but it is only a sum of costs, and does not have to be a real tour. The bound is perfect if the pretender costs exactly as much as the best tour.

- The price of **H** breaks up the star. Now the cheapest tree is the path A–B–H–C, i.e., the best tour without its edge from A to C. But this missing edge costs 4.4, and the pretender only has an edge for 3.6 instead. This is why the bound is still too low.
- The discount for **C** makes the edge from A to C cheaper, until it also costs 3.6. Now the pretender and the best tour cost the same.

The intuition is: good prices leave the pretender no way to be cheaper than a real tour.

## How `lower_bound` does it

[`lower_bound`](../guide.md#lower_bound) does what we have just seen, only for many cities:

1. Start without prices.
2. Build the cheapest tree and compute the bound.
3. Raise the prices of cities with too many edges, lower those of dead ends, and repeat this 100 times. This is the loop that we know from [here](edges.md#how-do-we-find-good-prices).
4. Take the highest bound.

One detail is important, since we want a proof. With 100,000 cities, there are 5 billion edges, so the trees may only use a small part of them, just like in `solve`. But maybe one of the ignored edges would have made the tree cheaper, and then our bound would be too high! That is why `lower_bound` checks this and corrects the result. `solve` skips this check, since it only needs good prices and no proof.

**Note:** For matrices with different costs in both directions, it also uses the [assignment problem](variants.md#asymmetric-matrices). Each tour is an assignment as well, so the cheapest assignment is a lower bound, too.

## Why is there still a gap?

For most instances, there are no prices for which the pretender is as expensive as the best tour. It always finds a way to be cheaper by not being a tour, for example with a junction here and a dead end there. Then the bound stays a bit below the best tour, whatever we do. For cities spread evenly, the **best tour is typically 0.5 to 0.9% above the bound**.

So a gap has two parts that we cannot tell apart: the part where *our tour is too long*, and the part where *the bound is too low*. If `solve` ends with a gap of 0.8%, the tour may well be optimal.

Can we close the gap? For small instances, yes. `solve_exact` splits the problem into cases, such as "tours that use this edge" and "tours that do not". In each case, we know more, so the bounds get better. If the bound of a case is not below the length of our best tour, we can forget the whole case. When no case is left, the tour is proven to be optimal.

## Gap or excess?

Now to the numbers on these pages, such as the 0.13% in the [table](index.md#which-methods-are-used) for `solve`. These are **not** gaps, but something else:

| | Compares the tour with | What it tells you |
|---|---|---|
| **Gap** | the lower bound | a guarantee: the tour is *at most* this much too long |
| **Excess** | the best tour, or the best one that anybody has found | how much too long the tour is, *if* this best one is really the best |

Why do we not use the gap everywhere? Because it is too coarse. If one tour has a gap of 0.80% and another one 0.90%, then most of both numbers comes from the bound. The excess removes this part, so it is better for comparing methods.

But where do we get the best tour from? There are three cases:

1. **It is known.** Many public test instances were solved to proven optimality by others, some with years of computing time.
2. **We can compute it.** This works for small instances with `solve_exact`.
3. **We do not know it.** Then we take the shortest tour that any of our runs has found, including runs that took much longer. This is what we did for the 0.13% and the other numbers in that table. (The table about [what each trick is worth](index.md#what-is-each-trick-worth) is simpler: it compares with the full `solve` and needs no best tour.)

To be honest, the third case is an educated guess. If there is an even shorter tour that none of our runs has found, all excesses are slightly too small. But this would hit all methods in the same way, so we still see which one is better.

## Try it yourself

```python
import numpy as np
import dashing_salesman as ds

xy = 1000 * np.random.default_rng(0).random((100, 2))
instance = ds.Instance.from_coordinates(xy)
bound = instance.lower_bound()

for trip in [instance.nearest_city(), instance.solve(time_budget=1)]:
    print(f"length {trip.cost:.0f}, at most {100 * (trip.cost / bound - 1):.1f}% too long")

best = instance.solve_exact(time_budget=30)
print(f"best tour {best.cost:.0f}, proven: {best.proven_optimal}")
```

```text
length 10133, at most 29.3% too long
length 7872, at most 0.5% too long
best tour 7872, proven: True
```
