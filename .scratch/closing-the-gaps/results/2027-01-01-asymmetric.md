LKH for matrices: {(200, 1): 'ALPHA prices=YES WALK', (200, 10): 'ALPHA prices=YES WALK', (200, 60): 'ALPHA prices=YES WALK', (1000, 1): 'POPMUSIC prices=NO WALK', (1000, 10): 'POPMUSIC prices=YES WALK', (1000, 60): 'ALPHA prices=YES GREEDY'}
| Instance | Best known | Time | solve | lkh | linkern | fast-tsp | or-tools |
|---|---|---|---|---|---|---|---|
| ftv170 | 2755 | 1 s | 0.000 | 0.000 | 0.000 | 0.000 | 23.848 |
| ftv170 | 2755 | 10 s | 0.000 | 0.000 | 0.000 | 0.000 | 13.358 |
| ftv170 | 2755 | 60 s | 0.000 | 0.000 | 0.000 | 0.000 | 6.134 |
| rbg443 | 2720 | 1 s | 0.000 | no tour | 0.294 | 0.110 | 16.287 |
| rbg443 | 2720 | 10 s | 0.000 | 0.000 | 0.110 | 0.110 | 1.324 |
| rbg443 | 2720 | 60 s | 0.000 | 0.000 | 0.000 | 0.147 | 0.588 |
| rtilt1000.20 | 29224170 | 1 s | 0.025 | 25.363 | no tour | 13.431 | 23.125 |
| rtilt1000.20 | 29224170 | 10 s | 0.025 | 0.226 | 160.270 | 2.841 | 12.325 |
| rtilt1000.20 | 29224170 | 60 s | 0.025 | 0.151 | 108.785 | 2.652 | 6.586 |
| disk1000.20 | 46662510 | 1 s | 0.000 | 1.570 | 18.131 | 2.557 | 121.464 |
| disk1000.20 | 46662510 | 10 s | 0.000 | 0.012 | 6.780 | 2.287 | 113.667 |
| disk1000.20 | 46662510 | 60 s | 0.000 | 0.000 | 4.185 | 2.060 | 74.127 |
| shop1000.20 | 1269796 | 1 s | 0.002 | 9.671 | 29.348 | 9.006 | 13.027 |
| shop1000.20 | 1269796 | 10 s | 0.001 | 0.095 | 26.879 | 10.505 | 12.671 |
| shop1000.20 | 1269796 | 60 s | 0.000 | 0.000 | 24.437 | 7.507 | 5.857 |
| super1000.20 | 5518 | 1 s | 0.000 | 0.381 | 1.124 | 0.145 | 10.855 |
| super1000.20 | 5518 | 10 s | 0.000 | 0.272 | 0.652 | 0.036 | 9.804 |
| super1000.20 | 5518 | 60 s | 0.000 | 0.000 | 0.417 | 0.000 | 9.478 |
| stilt1000.20 | 45917180 | 1 s | 0.552 | 13.424 | 39.505 | 4.248 | 19.524 |
| stilt1000.20 | 45917180 | 10 s | 0.135 | 0.106 | 15.169 | 2.461 | 15.847 |
| stilt1000.20 | 45917180 | 60 s | 0.084 | 0.022 | 6.057 | 1.397 | 10.826 |

In time: 1.1 times the limit plus 1 s. failed: the program broke down.
no tour: none in time, or a converted solver's tour parted a city from itself with both conversions.
Conversion: linkern and fast-tsp first ran with a low price for parting a city (better tours in a small test). The 20 runs without a valid tour then ran again with a high price. The only cell still empty for that reason is linkern, rtilt at 1 s; LKH's empty cell (rbg443, 1 s) is a timeout.
LKH's limit includes reading its matrix. linkern's -t does not; reading only counts against the deadline.

Runs from the strict conversion: linkern shop1000.20 1 s seed 1, linkern rtilt1000.20 10 s seed 1, linkern shop1000.20 10 s seed 1, linkern shop1000.20 60 s seed 1, linkern shop1000.20 1 s seed 2, linkern stilt1000.20 1 s seed 2, linkern rtilt1000.20 10 s seed 2, linkern shop1000.20 10 s seed 2, linkern shop1000.20 60 s seed 2, linkern rtilt1000.20 1 s seed 3, linkern disk1000.20 1 s seed 3, linkern shop1000.20 1 s seed 3, linkern shop1000.20 10 s seed 3, linkern shop1000.20 60 s seed 3, fast-tsp rbg443 1 s seed 1, fast-tsp rbg443 1 s seed 2, fast-tsp rbg443 1 s seed 3, fast-tsp rbg443 10 s seed 3

LKH settings: {'200 cities, 1 s': 'ALPHA prices=YES WALK', '200 cities, 10 s': 'ALPHA prices=YES WALK', '200 cities, 60 s': 'ALPHA prices=YES WALK', '1000 cities, 1 s': 'POPMUSIC prices=NO WALK', '1000 cities, 10 s': 'POPMUSIC prices=YES WALK', '1000 cities, 60 s': 'ALPHA prices=YES GREEDY'}
Longest wall time over the budget: {'solve': 0.08, 'lkh': 1.1, 'linkern': 0.2, 'fast-tsp': 0.68, 'or-tools': 0.87, 'linkern-strong': 0.15, 'fast-tsp-strong': 0.22}
