# gd-seedcrack
A seed cracker for GD levels. This program requires Rust v1.88 or higher to compile.

## config files
This program requires a config file to run. This file must be a JSON file and contain only these two fields:
- `level`: The path to the level's .gmd relative to the config file.
- `criteria`: The criteria by which to crack a seed. To find the criteria you need, see the following steps:

## criteria
A list of criteria can be obtained from doing the following:
1. Leave the `criteria` field of your config file blank. Run the program with the `--info` flag enabled.
2. If it was able to read the GD level file, it will print all advanced random triggers it found in the level in order of x-position, EXCLUDING any whose x-position is 0 or less.
3. From this list of triggers, you must construct a list of desired resultant groups from each one. This list *MUST* be ordered in chronological order, which for classic levels would mean in order of x-position.

> [!NOTE]
> If the program prints `Couldn't read level!`, the .gmd in the config file is **corrupted**. The program will not work with a corrupted file.

## usage example
We first read all triggers:
```
Found adv rand trigger @ (301.0, 285.0) with chances: g2 with 50 chance, g3 with 50 chance
Found adv rand trigger @ (2460.0, 555.0) with chances: g121 with 50 chance, g123 with 50 chance
Found adv rand trigger @ (3971.0, 345.0) with chances: g2 with 50 chance, g5 with 50 chance
Found adv rand trigger @ (6225.0, 345.0) with chances: g117 with 50 chance, g2 with 50 chance
Found adv rand trigger @ (6750.0, 855.0) with chances: g2 with 95 chance, g113 with 5 chance
Found adv rand trigger @ (6765.0, 855.0) with chances: g2 with 10 chance, g8 with 10 chance
Found adv rand trigger @ (7215.0, 915.0) with chances: g2 with 50 chance, g10 with 50 chance
...
```
We then cross-reference this with the actual level to see which triggers do not actually get triggered.
```
Found adv rand trigger @ (301.0, 285.0) with chances: g2 with 50 chance, g3 with 50 chance          <-- we want group 2
Found adv rand trigger @ (2460.0, 555.0) with chances: g121 with 50 chance, g123 with 50 chance     <-- does not get triggered
Found adv rand trigger @ (3971.0, 345.0) with chances: g2 with 50 chance, g5 with 50 chance         <-- we want group 2
Found adv rand trigger @ (6225.0, 345.0) with chances: g117 with 50 chance, g2 with 50 chance       <-- outcome does not matter
Found adv rand trigger @ (6750.0, 855.0) with chances: g2 with 95 chance, g113 with 5 chance        <-- does not get triggered
Found adv rand trigger @ (6765.0, 855.0) with chances: g2 with 10 chance, g8 with 10 chance         <-- we want group 2
Found adv rand trigger @ (7215.0, 915.0) with chances: g2 with 50 chance, g10 with 50 chance        <-- we want group 2
...
```
When writing a list of criteria, all triggers must be considered and done so in the order that they are printed by the program.
A criterion is a single number that is the desired group ID for that particular trigger. Here, the first criterion in the list
will be `2`, since we want group 2 to be activated in the first trigger.
In the case that a trigger does not get activated, use a `0` to mark it as inactive.
In the case that a trigger's output does not matter, use a `-1` to mark it as irrelevant.
Now, we end up with the following criteria, which we can insert into the config file:
```
[2, 0, 2, 0, -1, 2, 2, ...]
```
This is the same list of criteria as in `chompstep.json`, which was used to crack the seed for Chompstep, a notoriously RNG-heavy level.

> [!NOTE]
> For speed reasons, this program will not process triggers with more than 4 groups on the GPU. 