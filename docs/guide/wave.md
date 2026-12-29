# Wave: how to

Wave is the app for optics. Its one job: check what was measured on a lens or a display against the written spec, and say by how much. "Wave" is a working name.

New here? [Getting started](start-wave.md). Many more jobs are on the command line: [every command](commands-wave.md). An answer looks wrong? [Report it](report.md).

It traces rays only through a lens that you type as a table (`wave rays --help`). It does not read the files of a lens design program or use the network. What it never checks is on its [limits page](wave-limits.md).

## Trace and draw a lens
**Trace an example lens** on the first page draws a made-up lens with its rays. **Type your own lens…** writes its two tables to a folder for you to change. The drawing is a section through the axis at the first wavelength; dashed rays do not get through. On the command line: `wave rays LENS.csv INDEX.csv "..." --to drawing.svg`. This part is new and UNTESTED.

## The job: check a measured file against a spec
1. Make two text files, as below. To start from files that work, open an example on the first page, click **Save these as files…** and pick a folder. **Save an example as files…** on the empty **Check** page does the same. A file that is already there is never written over.
2. On **Check**, click **Open spec…** and **Open measured file…**, or drop both on the window. A table from a bench also needs a layout: see [A table from a bench](#a-table-from-a-bench).
3. Read the result. Each line of the spec gets PASS, FAIL with how far off it is, or Not checked with the reason.
4. **Save report…** writes a page to hand in. **Export to Excel…** writes a workbook.

Wave looks at the open files every two seconds, also while another window such as your editor is in front, and it looks at once when you come back to it. When a file changed, the old result goes and the new one comes by itself. While a file is still being written, is gone or cannot be read, the page says Not checked with its name. A changed spec, measured file or layout takes a sign-off off, and Wave says so. When a file changed right before you make a report, none is made: look at the new result first. On **Jobs** a result goes when a file that it was made of changes: the page names the file, and you press **Run** again. That is a file or folder that you chose, a file or folder that a chosen file names, such as a folder of pictures in a plan, and a file that a named file names. It is also every other file that the job opened, however far on and however large, such as a text file of limits that you typed in a box, and a picture that comes into a folder inside a folder of a lot. For those a save dialog that is open is not stopped, so look at the page before you save. While another job runs, such a result cannot go yet: its job is closed until the other one has ended, and the page says so. This part is new and UNTESTED.

## The spec file
Plain text, one requirement on each line. A limit is `>=`, `<=` or a range such as `-2 .. 2 %`. A line that starts with `#` is a comment, also when Excel put it in quotes because it has a comma, with nothing in the cells behind it. The other text files of Wave take comments the same way. Commas separate the cells. In a file with semicolons, change decimal commas to points, then each semicolon to a comma. Cells that you copy out of Excel into a text file have tabs between them: change each tab to a comma in the same way, or save the sheet as CSV. This holds for the measured file too.

```text
mtf, 30 lp/mm, field 0.7, >= 0.35
distortion, field 1.0, <= 2 %
distortion, whole field, <= 2 %
eyebox width, >= 10 mm
```

A `<=` limit on distortion is about its size: -2.5 % fails 2 %. Use a range to limit the number with its sign.

For the largest distortion over the field write `whole field`, or a range such as `fields 0 .. 1.0`. `lateral color` takes the same words. Every measured point must hold, and the worst one decides and is named. It passes only when both ends of the field and a point between them were measured, and otherwise the answer names the part that is missing. The axis may be missing for distortion, where it is 0 by its meaning, when the first field is near it. A field without a unit goes from 0 to 1, and one in percent from 0 to 100 %. No file says where a field in degrees or mm ends, so write its range: `fields 0 .. 30 deg`. With `whole field` such a file is Not checked, and so is one with names for the points, unless a point fails. A limit on MTF is at one field point: write one line for each. This part is new and UNTESTED.

## The measured file
CSV. The column names first, then one measured number on each line. Write no decimal commas and no quotes. Excel files are not read: save them as CSV. The commas that Excel then adds at the end of a line, and lines of commas alone, are passed over, here and in the other CSV files of Wave.

```text
quantity,frequency,field,value,unit
mtf,30 lp/mm,0.7,0.41,
distortion,,1.0,-1.2,%
eyebox width,,,11.5,mm
```

A number counts only at exactly its frequency and field. Wave never guesses between two measured points.

A column `defocus` says how far from focus a row was measured, such as `0.05 mm`. A row out of focus is not taken for the value in focus. The unit may stand in the heading instead, as `defocus_mm`. This part is new and UNTESTED: the unit in the heading.

A quantity that Wave does not know is listed after the results as not used. If its name has one or two wrong letters, such as `luminence`, the lines that its row could count for are Not checked. Correct the name and save the file. `wave warp` makes no map from a file with `distorsion`, and `wave conventions` does not say that such files agree. `Relative illuminance` is read as `relative illumination`.

For several units in one file, add a column `part`. Each part is judged from its own rows, and every part must hold. The headline names the part that decides: of those that fail, the one furthest over for its limit.

A value has three digits, and more when it is close to its limit: 0.116 % against 0.1 % is never written as 0.1 %.

## A table from a bench
Many benches write a table: one row for each frequency and one column for each field. Such a table does not name the columns quantity and value, so it needs a **layout**. That is a small text file that says once what each column is. You use it again for each new table with the same headings. This part is new and UNTESTED: `cycles/mm`, `temperature`, `radius` and `ray` in a layout.

This is an example table that we typed. It is not an export of a bench. Its cells have tabs between them:

```text
Frequency	T 0	S 0	T 0.7	S 0.7	Dist	Remark
10	0.82	0.81	0.71	0.64	-1.6	
20	0.66	0.65	0.55	0.47		
30	0.52	0.51	0.41	0.33		
40	0.40	0.39	0.29	OVLD		signal too high
```

This is its layout:

```text
separator = tab
decimal = point
heading starts with = Frequency
frequency column = Frequency, unit lp/mm
column "T 0" = mtf, field 0, tangential
column "S 0" = mtf, field 0, sagittal
column "T 0.7" = mtf, field 0.7, tangential
column "S 0.7" = mtf, field 0.7, sagittal
column "Dist" = distortion, field 1.0, unit %, once
not used = Remark
```

With the limits `mtf, 30 lp/mm, field 0, >= 0.50` and `mtf, 30 lp/mm, field 0.7, >= 0.35`, the first gets PASS with 0.01 to spare, by the sagittal 0.51. The second gets FAIL by 0.02, by the sagittal 0.33. A limit at 40 lp/mm and field 0.7 is Not checked, because the cell has OVLD in it.

1. Open the table with **Open measured file…**. The page says that it needs a layout.
2. Click **Open layout…**. If you have none, click **Start a layout from this table…**. That writes a file with every heading in it. Where a column has one number and empty cells, it proposes the word `once`.
3. Fill in what is blank in a text editor and save it. Wave reads it again when you come back. A layout with a blank meaning is refused.
4. Read the list of columns above the results. It says what each column was read as. A wrong word in the layout puts a number at the wrong point, and Wave cannot see that.

The lines of a layout:

- `separator` is `tab`, `semicolon` or `comma`. `decimal` is `point` or `comma`, and `point` when the line is left out.
- `heading starts with` has the first words of the line with the headings. The lines above it are not read, and the report says how many there are.
- `frequency column` has the heading and the unit: `lp/mm`, `cycles/mm` or `cycles/degree`. The unit is never assumed.
- `column "HEADING"` has the quantity first, as in a measured file. Then come `field 0.7` or `point P3`, `tangential` or `sagittal`, and the unit, such as `unit %`. If needed add `wavelength 550 nm`, `temperature`, `radius`, `ray`, `eye left` or `defocus 0.05 mm`. A field without a unit is a part of the full field, from 0 to 1. A quantity that Wave does not know, such as a misspelled one, is refused with the nearest names.
- `once` at the end of a `column` line, after a comma, says that the value is written in one row only, such as a distortion that does not depend on the frequency. Without that word an empty cell in the column is Not checked, because a reading that failed looks the same.
- `part column` has the heading of the serial number. Each part is judged from its own rows.
- `not used` lists the columns that you leave out. `column "Remark" = not used` does the same for one column. Every column is named once in the layout.

The run stops, with the name or the line, when a column is not named, when the table has no column of that name, when a heading is there twice, when two columns have one meaning, when a row has more or fewer cells than the headings, and at a second line of headings. An empty cell, `-`, `n/a`, `NaN`, `OVLD` and a number of 9.9E37 or more are Not checked, never 0. In a column with the word `once`, as `Dist` above, the empty cells are left out. That works only when the column has one number, or one for each part, and each frequency is there once.

A table may be UTF-8, or UTF-16 with its mark at the start. The report has the SHA-256 of the table and of the layout.

## The sharpness of a camera or a lens
Take a picture of a straight edge that leans 5 deg or so, with both sides away from full black and full white, and save it as PNG, TIFF or JPEG. `wave edge` reads the MTF from it, and on **Jobs** it is **MTF from a slanted edge**.

```text
wave edge edge.png "area 40 40 100 100, linear, picture height 2592 px, mtf50 >= 1300 LW/PH"
```

Keep the quotes around everything behind the name of the file. Without them the command line takes `>` as an order to write into a file, and the limit is lost.

MTF50 is the frequency at which the MTF has fallen to half of its value at zero. MTF50P is against the peak of the curve, which counts for a sharpened picture. MTF30 and MTF20 are read the same way. A limit is in `cy/px`, in `cy/mm` or `lp/mm` with `pixel 3.45 um`, or in `LW/PH` with the picture height of the camera.

A dead pixel away from the edge is left out, and the answer says where it is. Pixels at full black or full white in the rise of the edge stop the answer, because a cut-off edge looks sharper than it is. One or two lone pixels there, such as dead or hot ones, are left out: see [A lone pixel on the edge](#a-lone-pixel-on-the-edge). A bright side can also be clipped below the top of the range. Then it has one value while the dark side shows noise, and the result is Not checked. With too little noise to tell by, Wave looks at the end of the rise. When a tenth of the area has one value, below full white or above full black, and the rise stops at once there, the edge is Not checked. A rise that runs out slowly into a flat, even white is judged. When the rise that stops is no longer than 1.5 pixels, the edge can also be as sharp as a pixel, as in a drawn picture without any blur. The answer is then Not checked and says that this cannot be told. A small loss, of less than about a twentieth of the step, can stay unseen: MTF50 is then up to about a tenth too high. In 8 bit the answer warns whenever the bright side shows no noise. This part is new and UNTESTED. Keep the brightest part well under the limit of the camera. Beside each number stands its doubt, from the method, the noise and uneven light. When the light changes a lot across the edge, the answer warns you and the doubt is wider: light the chart evenly. A limit inside the doubt is Not checked: "Too close to call". The doubt is for this one picture. Take several with the focus set again to have in it how much the camera itself varies: see [Several pictures of one camera](#several-pictures-of-one-camera).

A colour picture needs a channel: `channel luminance`, or `red`, `green` or `blue`. A picture with an orientation tag is turned first, and pixels are counted in the turned picture.

A JPEG is compressed, and most cameras sharpen it. Compression rounds fine detail, which can lower or raise the MTF. Wave reads from the file how coarse the rounding is and makes the doubt wider for it, so a strong compression ends in Not checked and not in a wrong answer. Sharpening makes MTF50 higher than that of the lens. When the curve rises over 1 the answer says so. To judge a lens alone, take a raw picture and save it as a linear TIFF of 16 bit in colour. A picture straight from the sensor, before its colours are made, is refused, and so is a TIFF that holds more than one picture.

A lens can bend the edge. Read along a straight line, a bent edge looks softer than it is. The answer prints the bow in pixels and warns when it lowers the MTF. `fit curve` reads the edge along its bend.

Many edges in one picture go into a file of regions, in pixels from the upper left corner:

```text
name,x,y,width,height
C1,1890,1240,100,100
UL,60,50,100,100
```

`wave edge chart.png "regions regions.csv, linear, corner mean mtf50 >= 0.2 cy/px, weighted mean mtf50 >= 0.25 cy/px"` reads the picture once and gives every region, the mean and the lowest of the centre, part way and corner groups, and the weighted mean. A region is in the centre up to 30 % of the way to a corner and part way up to 75 %. The weights are 1, 0.75 and 0.25. Change them with `borders 30 70 %` and `weights 1 1 1`, or name the group in a sixth column, `group`. A region without an answer makes its group Not checked.

Wave can find the edges of a chart by itself:

```text
wave edge chart.png "find 15 squares, linear, mtf50 >= 0.18 cy/px, corner mean mtf50 >= 0.2 cy/px" --to report.html --to found.csv
```

It looks for dark squares on a brighter ground that lean 2 to 15 deg and stand apart from each other, and reads the middle of the four sides of each. A checkerboard, whose squares touch, needs a file of regions. The sides are named by row, column and side, such as `r1c2 left`. Type how many squares the chart has: when another number is found, the answer is Not checked, because a square that was missed may be the worst one. The means of the groups, the weighted mean, min over max and a limit on one side by its name are then Not checked too, and the answer names the place of the grid that has no square, such as `row 3, column 5 (about x 900, y 500)`. When too many places are empty, or a whole row is missing, it says that it cannot tell. When squares are missing, a minimum that is already too low stays a FAIL. A limit on each region is still held against those that were found. This part is new and UNTESTED. `find squares` without a number shows what is found. `--to found.csv` writes the regions as a file for the next picture from the same place.

`unit 0042` and `--to report.html` write a page to hand over: the unit number, each limit with PASS, FAIL or Not checked, the picture with its regions, the table, the MTF curves, the settings, the SHA-256 of the files and lines to sign. With many regions it also draws MTF50 against the distance from the middle and MTF50 over the picture. `--to report.xlsx` writes the same as a workbook.

### A lone pixel on the edge
One or two pixels at full black or full white in the rise of an edge do not take the answer away when each one is alone. That means: it is far from all pixels at its distance from the edge, its neighbors fit in, and the area has no more pixels at full black or full white. Wave leaves such a pixel out, and a warning gives its place. The picture does not show the cause. A dead or hot pixel, dust, or a spot of light smaller than a pixel look the same, so look at that place in a second picture.

A missing pixel changes the MTF a little. So Wave reads the edge again with the lowest, the middle and the highest value that fit in that place, and adds what this changes to the doubt. The warning gives the largest change. PASS or FAIL counts only when the limit is outside that wider doubt. A limit near the value is Not checked: "Too close to call". This holds for each limit: MTF50 and the like, the MTF at one frequency, the mean and the minimum of a group, the weighted mean and min over max. Three or more such pixels are Not checked. This part is new and UNTESTED: the number that the warning gives, and MTF50P, MTF30 and MTF20.

### Several pictures of one camera
Leave the camera and the chart where they are, set the focus again before each picture, and give all the pictures one after the other:

```text
wave edge 1.png 2.png 3.png 4.png 5.png "regions regions.csv, linear, unit 0042, corner mean mtf50 >= 0.2 cy/px" --to report.html
```

Each edge then has the mean MTF of all the pictures. The doubt also has room for how much the pictures differ: the 95 % interval of the mean by Student's t. Two pictures say little about that, so take three or more. A limit that the mean passes and that one picture alone fails is Not checked, and the picture is named. An edge that cannot be read in one picture, or that lies somewhere else in it, is Not checked. The same picture twice, or a picture of a different size, is refused. The page shows the first picture with its regions, a table with MTF50 in each picture, the mean and the standard deviation, and the SHA-256 of every picture. On **Jobs** choose all the pictures together. This part is new and UNTESTED: choosing several pictures on **Jobs**.

If a dead pixel has also changed the pixels round it, as in a JPEG or in a colour picture from a sensor with a colour filter, that region stays Not checked. Move the region along the edge until the pixel lies outside. For squares that Wave finds, write the regions with `--to found.csv`, change that one and type the file after `regions`.

### A production lot
Put one picture from each camera or lens in a folder, named by the number of the unit, and give the folder instead of a picture:

```text
wave edge lot-17 "units 24, find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px, weighted mean mtf50 >= 0.25 cy/px" --to lot-17.html --to lot-17.xlsx
```

Every unit is held against the same limits, at the same regions. There is one line for each unit: those that failed first, then those that were not checked, then those that passed, and in each the one with the least margin first. The page and the workbook also have what failed on each unit, the lowest, mean and highest value and the standard deviation over the lot, and the SHA-256 of each picture. On **Jobs** it is **Sharpness of many units**.

Type how many units the lot has with `units 24`: when a picture is missing, the lot is Not checked. Two pictures of one name, such as `7.png` and `7.tif`, count as one unit. A picture that cannot be read, the same picture under two names, a picture of another size than most, and a raw file or another kind of picture that Wave does not read and that has no PNG, TIFF or JPEG of its name are Not checked too. So is a folder in the folder that holds more pictures, that cannot be opened, or that goes too deep to look through, unless you typed the number of units. One picture says nothing about how the same unit does the next time, so measure one unit several times first, to know the spread of your setup.

## A transmitted wavefront
For a map of the light behind a lens or a window, put the word `transmitted` in the line of `wave figure`. The file has the heading `x_mm,y_mm,wavefront_waves`, or `wavefront_nm`.

```text
wave figure map.csv "transmitted, wavelength 632.8 nm, out to 10 mm, rms <= 0.07 waves, pv <= 0.25 waves"
```

Piston, tilt and power are removed by least squares, and `rms` and `pv` (highest less lowest) are of what is left. The map is for light that went through once. If it went through twice and the instrument did not halve the map, halve it first. A map that has a point twice is refused, because the rms would count it twice. Without the word the map is a surface, and its heights are half of what the wavefront shows.

## A bandpass coating
On **Jobs**, **Bandpass coating** (new, UNTESTED) makes a filter from two materials for the center and the width at half height that you want. It starts from a cavity between two quarter wave stacks and then searches every thickness. The command is `wave multilayer new TABLE.csv "bandpass 550 nm width 10 nm within 0.5 nm of TiO2 SiO2, ..." --to filter.csv`. A filter with one cavity lets light through again beside its dark bands, so write a limit for every band that has to be dark.

## A sign-off
**Open sign-off…** puts names, dates and a statement under the result, as people typed them. Dropping the file on the window does the same. Wave does not check who typed them. A name that is missing stays a line to sign by hand.

## Calc and Jobs
**Calc** works out one typed line at every key, for example `beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm`. A flat surface has the radius `inf` or `flat`, here and in every file with a radius. **Save report…** and **Export to Excel…** write the line as typed and every value with its unit, or why there is none. **Jobs** has the other jobs of the command line. After **Run the example**, the page and the saved result say that it is made up for as long as a file or a number of the example is still in a box.

## The command line
`wave check SPEC.csv MEASURED.csv --to report.html` does the same check, and `wave check SPEC.csv TABLE.txt --layout LAYOUT.txt` reads a table with its layout. `wave --help` lists every spec line. `wave COMMAND --help`, such as `wave coating --help`, says what one command takes and gives one example. It opens and writes no file. Write each file name on its own and the cells in one pair of quotes: `wave merit LENS.csv INDEX.csv "wavelength 587.6 nm, beam 10 mm, field 0 deg, ..."`. Exit codes: 0 all passed, 2 bad input, 3 a requirement failed, 5 nothing failed but something was not checked.
