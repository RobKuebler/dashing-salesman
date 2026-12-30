# Variants and speed

So far, we have looked at round trips through points on a map, with one core. The world is not always that nice. Let us see what `solve` does in all the other cases, and why it is fast.

## Several cores

Your computer has several cores, so none of them should be idle. If there is enough time, they [combine many tours](many-tours.md#several-cores) together. This is easy, because there is plenty of work to share. But what if there is only one tour? Every kick changes it. If four threads kicked the same tour at the same time, they would constantly step on each other's toes. There are two ways out.

If there is a bit less time, [one core kicks and the others combine](many-tours.md#a-safety-net). The two ways below are for even less.

### Small instances: everybody for themselves

Give each thread **its own copy** of the tour and its own random numbers, let all of them kick until the time is up, and take the best tour. Computer scientists call this **embarrassingly parallel**, because there is nothing clever about it: the threads do not even talk to each other.

Why does this help at all, if all of them do the same? Because kicks are a lottery. Say four threads end up with tours that are 0.1%, 0.2%, 0.3% and 0.4% above the best one. A single thread would have given you any one of these, so 0.25% on average. Now you get all four and keep the one with 0.1%.

`solve` does this for matrices, and for coordinates with fewer than 10,000 cities.

### Large instances: divide and conquer

With 100,000 cities, all threads would have far too few kicks for their whole tour, and four half-finished tours are not better than one. So we **divide the work**: cut the tour into four pieces and give one to each thread. The rule is that the first and the last city of each piece must stay where they are. This way, everybody can work in peace, and in the end the pieces still fit together.

```{image} ../_static/pieces.svg
:alt: The same tour cut into four coloured pieces, then cut at other places, then as a whole
```

The catch: nobody can improve anything **across the borders**. `solve` has two remedies for that:

- **Move the borders.** The tour is cut 5 times, each time at other places.
- **Let one thread look at everything.** This happens in the last quarter of each of these 5 rounds. It is important for clusters, because a [route kick](kicks.md#route-kicks) can only exchange ferries that are in the same piece. Without it, four cores were *worse* than one there.

`solve` does this for coordinates and from 10,000 cities on. Do not expect miracles: with 100,000 cities and 10 seconds, four cores gave tours that were [0.1 to 0.27% shorter](../performance.md#cores).

## Paths

What if you do not want to return to the start? We could write a second solver for that. But we are lazy, so let us [reduce](https://robert-kuebler.de/writing/solve-problem-a-with-algorithms-for-problem-b/) the problem to the one that we can solve already:

- **Both ends are fixed.** Put a rope between the end and the start, and tell the search that it must never cut it. This is a **locked edge**. Find a round trip, remove the rope, and you have your path.
- **Both ends are free.** Invent a **dummy city** that is right next to every other city, so going there costs nothing. In the finished round trip, remove it. Its two neighbours are the ends of the path. The search will place the dummy city where it saves the most, which is exactly where a path should have its gap.
- **Only the start is fixed.** Use both: a dummy city that is roped to the start.

```{image} ../_static/paths.svg
:alt: Three paths through seven cities, closed to round trips: by a rope from the end to the start, by a dummy city between both ends, and by a dummy city that is roped to the start
```

## Symmetric matrices

If you pass a matrix, `solve` does not know where the cities are. It only knows what it costs to get from one to another. There is no up or down, and hence no quadrants. So we need another way to choose the candidates. The search itself is the same, but it has fewer tools:

| | Coordinates | Symmetric matrix |
|---|---|---|
| Prices | yes | no |
| Candidates | from the tree and by quadrant | spread out, see below |
| Route kicks | yes | no |
| Several cores | yes | yes, but no pieces |
| [Many tours](many-tours.md) | up to 10,000 cities, or 31,623 with several cores, which also need [less time](many-tours.md#a-safety-net) | up to 1,500 cities |

Why twice "no"? A spanning tree and long edges only need costs, and a matrix has those. So we tried both, but prices and route kicks gave no reliable gain for matrices. (As you will see below, there *are* prices for asymmetric matrices.)

How do we avoid that all candidates are in the same cluster if we do not even know directions? Here is a neat trick. **Take the nearest city, and then ignore everybody who is closer to it than to you.** They live behind it, so to speak, and you can reach them through it. Then take the nearest of those that are left, and so on. The result is a set of cities in different directions, without ever using a direction. If there are fewer than 8, the nearest of the others fill up the list.

```{image} ../_static/spread-out.svg
:alt: A city chooses its nearest neighbour, ignores all cities that are closer to that one, takes the nearest of the rest, and ends up with three cities in different directions
```

The shaded areas are closer to a chosen city than to ours. (This is a map only to make it visible. `solve` just compares the numbers in the matrix.)

## Asymmetric matrices

Now it gets nasty. With one-way streets or a mountain in between, the way from A to B may cost something else than the way from B to A.

Why is this a problem? Because many moves, such as 2-opt, **turn a part of the tour around**. If both directions cost the same, that is free. If not, the cost of *every single arc* in this part changes:

```{image} ../_static/one-way.svg
:alt: Reversing a stretch changes the direction of every arc in it. Swapping two neighbouring stretches changes only three arcs
```

There are two ways out, and `solve` has a search for each of them.

**Never turn around.** We only use moves that let parts of the tour change places, as on the right. They exchange 3 or 5 arcs, but never 2 or 4. Why? Without turning anything around, a chain that exchanges 2 arcs always breaks the tour into two circles. But we can continue from there:

```{image} ../_static/circles.svg
:alt: A tour ABCDEFGHI. Exchanging two arcs gives the circles ABCGHI and DEF. Exchanging one more arc merges them to the tour ABCGHDEFI
```

Each further step does the same thing again: it cuts two arcs and swaps where they lead to. One of the two is always the arc that we have just put in to close the circle, so only one *more* arc of the old tour gets exchanged. And there are just two cases:

- Both arcs are in the **same** circle. Then the circle breaks into two, as in the first step of the picture.
- They are in **different** circles. Then these are merged into one, as in the second step.

So with each further arc, the number of circles goes up or down by exactly one. After 2 arcs we have 2 circles, after 3 arcs 1 or 3, after 4 arcs 2 or 4, and so on. A tour is *one* circle, and this is only possible after 3 arcs, 5 arcs, and so on. (The double bridge exchanges 4 edges without turning anything around, but it consists of two separate chains.)

This search needs its own kick as well. It picks a random place and swaps two neighbouring parts of the tour there, with at most 50 cities in total.

Wait, did we not say that a kick should be a blind spot of the local search? This one is not: it is one of the moves with 3 arcs, so the local search can take it back at once. It does not have to, though, since it takes the first improvement it finds, which is often another one. And this kick is so small and quick that there were 3 to 13 times as many per second as with the double bridge from [above](kicks.md#the-double-bridge). In our tests, that mattered more.

There are also prices again. They help to choose the candidates and guide the search, as we know it from [coordinates](edges.md#what-do-we-use-them-for). But instead of one price, each city gets two: one for **leaving** it and one for **entering** it.

Where do these prices come from? This takes two steps.

**Step 1: start with the assignment problem.** Every city picks a successor, no two cities pick the same one, and the total should be as cheap as possible. This is much easier than finding a tour, because the result may consist of several circles.

You can solve it like an **auction**. Let us look at just two cities A and B, which have to pick C and D as their successors:

```{image} ../_static/auction.svg
:alt: Going from A to C costs 2, from A to D 5, from B to C 3 and from B to D 9. With a price of 4 for entering C, A prefers D and B still prefers C. With discounts of 5 for leaving A and 7 for leaving B, the chosen arcs cost 0 and the others 1 and 2
```

1. Both want C, since it is cheaper for both of them. But only one can have it.
2. So entering C becomes more expensive, until one of them gives up. With a price of 4, A prefers D (5 instead of 6), while B still prefers C (7 instead of 9). Now everybody gets the cheapest successor, and nobody is in the way of anybody else. These are our prices for **entering**.
3. In the end, each city gets a discount for **leaving** it, exactly as large as what it pays now: 5 for A and 7 for B. Then all chosen arcs cost 0. All others cost at least 0, because everybody has already picked the cheapest one.

Is this really the cheapest assignment? Yes! Each assignment leaves each city once and enters each city once. So it pays *all* prices exactly once, no matter who picks whom, and the prices do not change which assignment is the cheapest. And with prices, nothing can beat a total of 0 if no arc costs less than 0. In our example, the choice costs 5 + 3 = 8 without prices, while the other one would cost 2 + 9 = 11.

This also shows what the prices are good for: with them, the cost of an arc tells us **how much worse it is than an ideal one**. An arc with a cost near 0 is a good candidate, even if it looks expensive in the matrix.

**Step 2: improve the prices with trees.** After step 1, all cities have one arc in and one arc out, but the circles are not connected. A spanning tree has the opposite problem: it is connected, but some cities have too many arcs or too few.

```{image} ../_static/assignment.svg
:alt: On the left, the cheapest assignment consists of several separate circles. On the right, the cheapest tree connects all cities, but some have several arcs that leave them and others none
:width: 620px
```

So we continue with the rounds that we [already know](edges.md#how-do-we-find-good-prices). In each round, we build the cheapest tree, ignoring the directions when we check if it is connected. If more than one arc of the tree leaves a city, leaving it becomes more expensive, and if none does, it becomes cheaper. The same goes for entering.

**Turn around, and do the accounting.** This is the usual search with moves such as 2-opt. It works in two stages:

1. **Search with the average.** While it follows a chain, it pretends that both directions cost the same, namely the average of the two. Then turning around is free, and everything works as before.
2. **Check with the real costs.** When a chain can be closed to a tour, it computes how much the tour *really* changes, including all the arcs that are turned around. Only if this is an improvement, the move is done.

The second stage sounds slow, because a part that is turned around can have thousands of arcs. But there is a neat trick. Look at this piece of a tour:

```{image} ../_static/running-sums.svg
:alt: Six cities in a row. The arcs cost 4, 3, 5, 2, 6 there and 5, 4, 4, 6, 3 back. The differences are +1, +1, −1, +4, −3, and their running sums 0, 1, 2, 1, 5, 2
```

For each arc, we write down how much more it costs to go back than to go there. Then we add up these numbers from left to right. Now assume that we want to turn around the shaded part. We could add up its arcs: they cost 3 + 5 + 2 = 10 there and 4 + 4 + 6 = 14 back, so turning around costs 4 more. But it is also just the **difference of the two circled numbers**: 5 − 1 = 4. Two look-ups and one subtraction, no matter how long the part is! (After each move, some of the running sums have to be updated. But most ideas are never carried out, so this happens much less often than the look-ups.)

Which one is better? If the directions differ a lot, the first one. If they are nearly the same, it is often the second one, because it has more moves to choose from. But we cannot be sure in advance. So if the costs look nearly symmetric, `solve` lets both **compete**: each gets a tenth of the time, and the better one continues. If there is enough time, it does so with [many tours](many-tours.md#paths-and-one-way-streets).

**Note:** Some matrices only pretend to be asymmetric. Take a distance plus 10 minutes of unloading at the destination. If you subtract the unloading time, everything is symmetric again. Since you have to unload everywhere exactly once anyway, this changes nothing about which tour is best. `solve` checks for this first.

## Up to 14 cities

For tiny instances, we do not need any of this. We can compute the best tour directly with **dynamic programming** ([Held and Karp, 1962](https://doi.org/10.1137/0110015)).

The key observation is that your future does not care about your past. Assume that you have visited Berlin, Hamburg and Bremen, and you are in Bremen now. Whether you came via Berlin–Hamburg or Hamburg–Berlin does not matter for the rest of the trip. So for each **set of visited cities** and each **current city**, we only have to remember the cheapest way.

For *n* cities, that makes about *n* · 2<sup>*n*</sup> entries. For 14 cities, these are 230,000, which is nothing. But each further city more than doubles it, so for 40 cities you would wait forever.

## Why is it fast?

The more kicks, the better the tour. So making the program faster makes the tours *shorter*. These are the most important tricks.

### Think first, then act

Most chains that the local search tries lead nowhere. So `solve` does not touch the tour while it is trying. Only when a move is certain to help, the tour gets changed.

But how do we know that the result would be one tour and not several circles, without building it? We do not have to walk through all 10,000 cities. If we cut 3 edges, the tour falls into 3 parts, and nothing changes *inside* of them. So it is enough to look at the **positions** of the loose ends:

```{image} ../_static/stretches.svg
:alt: A tour of 12 cities at the positions 0 to 11, cut into three parts. With the new edges 3–8, 11–4 and 7–0, we visit all parts. With 3–0, 7–11 and 8–4, the first part is a circle of its own
```

Start at position 0 on the left. This part leads us to 3, the new edge to 8, the part to 11, the new edge to 4, the part to 7, and the new edge back to 0. We have seen all 3 parts, so it is one tour. On the right, the first new edge already leads us back to 0. We have seen only one part, so there must be more than one circle. Since a move cuts at most 5 edges, this takes just a few jumps, no matter how large the tour is.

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

This changes nothing about the algorithm, but in an early test version, it gave about 40% more kicks. Not bad for giving things a new name!
