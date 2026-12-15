# Desktop widgets

Open **Fitur notch → Widget**, select a widget, then press **Tampilkan**.
Each widget opens a separate desktop window. Leaving the notch page keeps active
windows visible. Use **Sembunyi** or close the individual widget to turn it off.
All widgets start hidden on a new installation.

## Arrange windows

Drag a widget to move it. **Kunci** disables dragging. **Di atas**
keeps that widget above other windows. **Besarkan** switches between 218 × 114
and 296 × 158 logical pixels. **Terang** selects a light theme. **Opasitas**
cycles through 100%, 80%, 60% and 40%.

Positions are saved in physical screen coordinates. After unplugging a monitor,
select a missing widget in the notch and press **Reset** to place it back in the
default grid.

## Data sources

| Widget | Source |
| --- | --- |
| Jam, Tanggal, Baterai | Local Windows date, clock and power status |
| Musik | Current media title and artist |
| Salat | Next prayer and countdown from the island |
| Timer | Existing countdown, including focus and break modes |
| Catatan, Tugas, Minum | Shared live values from the in-notch daily journal |
| Galeri | One local JPEG or PNG |
| Cuaca | Current temperature and relative humidity from [Open-Meteo](https://open-meteo.com/en/docs) |

For **Galeri**, paste the absolute image path and press **Terapkan**. The
image is loaded when the widget opens or the source changes. If the file moves,
enter the new path. The widget stores a reference and leaves the photo in place.

For **Cuaca**, enter latitude and longitude using decimal points and a comma
between coordinates, such as `-6.2, 106.8`. Press **Terapkan**. The active
widget sends these coordinates to Open-Meteo when opened, when applied and
every 30 minutes. It does not use the prayer location. Hide the widget to stop
refreshes or clear the field and press **Terapkan** to remove the coordinates.
If offline, the widget retries at the next refresh. Weather data is provided by
[Open-Meteo](https://open-meteo.com/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The widget uses the [free API for non-commercial use](https://open-meteo.com/en/terms).

## Storage and lifecycle

Fidra saves the layout, visibility, styles, photo path and weather coordinates
locally in `%APPDATA%\FidraIsland\widgets.json`. Active windows reopen at startup.
The notch manager edits the layout used to create and update each desktop
widget. Widget content reads the existing `MainWindow` state. Only configured
weather widgets use an additional recurring timer. Image decoding, network
requests and layout file I/O run on background threads.
