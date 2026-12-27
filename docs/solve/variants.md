# Variants and speed

So far, we have looked at round trips through points on a map, with one core. The world is not always that nice. Let us see what `solve` does in all the other cases, and why it is fast.

## Several cores

We only have one tour, and every kick changes it. If four threads kicked the same tour at the same time, they would constantly step on each other's toes.

So we use **divide and conquer**: cut the tour into four pieces and give one to each thread. The rule is that the first and the last city of each piece must stay where they are. This way, everybody can work in peace, and in the end the pieces still fit together.

```{image} ../_static/pieces.svg
:alt: The same tour cut into four coloured pieces, then cut at other places, then as a whole
```

The catch: nobody can improve anything **across the borders**. `solve` has two remedies for that:

- **Move the borders.** The tour is cut 5 times, each time at other places.
- **Let one thread look at everything.** This happens in the last quarter of each of these 5 rounds. It is important for clusters, because a [route kick](kicks.md#route-kicks) can only exchange ferries that are in the same piece. Without it, four cores were *worse* than one there.

This is only worth it for large instances, so `solve` does it for coordinates and from 10,000 cities on. Do not expect miracles: four cores give tours that are [0.1 to 0.27% shorter](../performance.md#cores).

## Paths

What if you do not want to return to the start? We could write a second solver for that. But we are lazy, so let us [reduce](https://robert-kuebler.de/writing/solve-problem-a-with-algorithms-for-problem-b/) the problem to the one that we can solve already:

- **Both ends are fixed.** Put a rope between the end and the start, and tell the search that it must never cut it. This is a **locked edge**. Find a round trip, remove the rope, and you have your path.
- **Both ends are free.** Invent a **dummy city** that is right next to every other city, so going there costs nothing. In the finished round trip, remove it. Its two neighbours are the ends of the path. The search will place the dummy city where it saves the most, which is exactly where a path should have its gap.
- **Only the start is fixed.** Use both: a dummy city that is roped to the start.

## Symmetric matrices

If you pass a matrix, `solve` does not know where the cities are. It only knows what it costs to get from one to another. There is no up or down, and hence no quadrants. The search is the same, but it has fewer tools:

| | Coordinates | Symmetric matrix |
|---|---|---|
| Prices | yes | no |
| Candidates | from the tree and by quadrant | spread out, see below |
| Route kicks | yes | no |
| Several cores | yes | no |

How do we avoid that all candidates are in the same cluster if we do not even know directions? Here is a neat trick. **Take the nearest city, and then ignore everybody who is closer to it than to you.** They live behind it, so to speak, and you can reach them through it. Then take the nearest of those that are left, and so on. The result is a set of cities in different directions, without ever using a direction. If there are fewer than 8, the nearest of the others fill up the list.

## Asymmetric matrices

Now it gets nasty. With one-way streets or a mountain in between, the way from A to B may cost something else than the way from B to A.

Why is this a problem? Because many moves, such as 2-opt, **turn a part of the tour around**. If both directions cost the same, that is free. If not, the cost of *every single arc* in this part changes:

```{image} ../_static/one-way.svg
:alt: Reversing a stretch changes the direction of every arc in it. Swapping two neighbouring stretches changes only three arcs
```

There are two ways out, and `solve` has a search for each of them.

**Never turn around.** We only use moves that let parts of the tour change places, as on the right. They exchange 3 or 5 arcs, but never 2 or 4. Why? Without turning anything around, a chain that exchanges 2 arcs always breaks the tour into two circles. Each further arc either splits one circle or merges two, so the number of circles changes by exactly one. Hence, it can only be a single tour again after 3 arcs, 5 arcs, and so on. (The double bridge exchanges 4 edges without turning anything around, but it consists of two separate chains.) The kick swaps two neighbouring parts with at most 50 cities in total.

Wait, did we not say that a kick should be a blind spot of the local search? This one is not: it is one of the moves with 3 arcs, so the local search can take it back at once. It does not have to, though, since it takes the first improvement it finds, which is often another one. And this kick is so small and quick that there were 3 to 13 times as many per second as with the double bridge from [above](kicks.md#the-double-bridge). In our tests, that mattered more.

The prices change as well. Instead of one price, each city gets two: one for **leaving** it and one for **entering** it.

Where do these prices come from? This takes two steps:

1. **Start with the assignment problem.** Every city picks a successor, no two cities pick the same one, and the total should be as cheap as possible. This is much easier than finding a tour, because the result may consist of several circles. The usual algorithms solve it like an auction: if two cities want the same successor, entering that one becomes more expensive, until one of them picks another one. When everybody is happy, we have the prices for entering. The price for leaving a city then follows: it is a discount, exactly as large as what the city pays for its own successor, including the price for entering that one. So with both prices, all chosen arcs cost 0, and no other arc costs less.
2. **Improve them with trees.** With these prices, all cities have one arc in and one arc out, but the circles are not connected. A spanning tree has the opposite problem: it is connected, but some cities have too many arcs or too few. So we continue with the rounds that we [already know](edges.md#how-do-we-find-good-prices). In each round, we build the cheapest tree, ignoring the directions when we check if it is connected. If more than one arc of the tree leaves a city, leaving it becomes more expensive, and if none does, it becomes cheaper. The same goes for entering.

**Turn around, and do the accounting.** This is the usual search on the *average* of both directions. To know what turning around really costs, it keeps running sums of the differences, so it does not have to add up all the arcs each time.

Which one is better? If the directions differ a lot, the first one. If they are nearly the same, it is often the second one, because it has more moves to choose from. But we cannot be sure in advance. So if the costs look nearly symmetric, `solve` lets both **compete**: each gets a tenth of the time, and the better one continues.

**Note:** Some matrices only pretend to be asymmetric. Take a distance plus 10 minutes of unloading at the destination. If you subtract the unloading time, everything is symmetric again. Since you have to unload everywhere exactly once anyway, this changes nothing about which tour is best. `solve` checks for this first.

## Up to 14 cities

For tiny instances, we do not need any of this. We can compute the best tour directly with **dynamic programming** ([Held and Karp, 1962](https://doi.org/10.1137/0110015)).

The key observation is that your future does not care about your past. Assume that you have visited Berlin, Hamburg and Bremen, and you are in Bremen now. Whether you came via Berlin–Hamburg or Hamburg–Berlin does not matter for the rest of the trip. So for each **set of visited cities** and each **current city**, we only have to remember the cheapest way.

For *n* cities, that makes about *n* · 2<sup>*n*</sup> entries. For 14 cities, these are 230,000, which is nothing. But each further city more than doubles it, so for 40 cities you would wait forever.

## Why is it fast?

The more kicks, the better the tour. So making the program faster makes the tours *shorter*. These are the most important tricks.

### Think first, then act

Most chains that the local search tries lead nowhere. So `solve` does not touch the tour while it is trying. It only looks at the **positions** of the loose ends, and from these alone it can tell whether the result would be one tour or several circles. Only when a move is certain to help, the tour gets changed.

### Move the small part

The tour is a plain array, with a second one that knows the position of each city. Finding the next city takes a single look-up. The price is that a move has to rewrite parts of the array. But a tour is a circle, so nobody says which part has to move: we leave the **longest part** where it is and rewrite the others. With local kicks, those are usually short.

### Keep a diary

Most kicks get undone. Copying the whole tour before each kick would be a waste, since only a few places change. So `solve` writes down what it overwrites and, if necessary, plays it back.

### Close cities get close numbers

Your processor is fast, but your memory is slow. That is why the processor always loads a bit more than you asked for, hoping that you need it soon. So it pays off if things that are used together are **stored together**.

The search jumps from a city to its neighbours on the map all the time. If the neighbours of city 17 are 4,711 and 9,038, each step is a long way through the memory. So before the search, `solve` gives the cities new numbers along a **Hilbert curve**. This is a line that visits the whole map without ever jumping, so cities with similar numbers are close together on the map.

```{image} ../_static/hilbert.svg
:alt: Going through 400 cities by number jumps all over the map. After renumbering along a Hilbert curve, each step is short
:width: 620px
```

This changes nothing about the algorithm, but in the prototype, it gave about 40% more kicks. Not bad for giving things a new name!
