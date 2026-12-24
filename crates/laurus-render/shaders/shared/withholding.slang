module withholding;

import shared.buffered;
import shared.scattering;
import shared.viewed;
import shared.world;

public static const uint PIXELS_OF_A_CELL = 32;
public static const uint RUNGS = 8;

static const float STOPS_OF_A_RUNG = 2.0;

public struct Withheld
{
    public float3 shown;
    public float3 beyond;
    public float squares;

    public static Withheld nothing()
    {
        Withheld withheld;

        withheld.shown = 0.0;
        withheld.beyond = 0.0;
        withheld.squares = 0.0;

        return withheld;
    }

    public static Withheld of(float4 found)
    {
        Withheld withheld;

        withheld.shown = 0.0;
        withheld.beyond = found.rgb * (1.0 - found.a);

        float bright = luminance(withheld.beyond);

        withheld.squares = bright * bright;

        return withheld;
    }

    [mutating]
    public void takesAPartOf(Withheld other, float part)
    {
        shown += other.shown * part;
        beyond += other.beyond * part;
        squares += other.squares * part;
    }

    [mutating]
    public void adds(Withheld other, float share)
    {
        shown += other.shown * share;
        beyond += other.beyond * share;
        squares += other.squares * (share * share);
    }
};

public struct Rungs
{
    public uint lower;
    public uint upper;
    public float part;

    public static Rungs litBy(float light)
    {
        float at = log2(max(light / frame.exposure, 1e-12)) / STOPS_OF_A_RUNG;
        int below = int(floor(at));
        Rungs rungs;

        rungs.lower = uint(below) % RUNGS;
        rungs.upper = uint(below + 1) % RUNGS;
        rungs.part = at - floor(at);

        return rungs;
    }
};

bool onlyTheCoatMirrorsAt(uint2 pixel)
{
    return anyIsPolished()
        && specular[pixel].a < SMOOTH_AS_A_MIRROR
        && Polish.roughnessBeneath(polishes[pixel]) >= SMOOTH_AS_A_MIRROR;
}

public float arrivingAt(uint2 pixel, float3 scattered, float3 mirrored)
{
    float3 scatters = scatteredColourAt(pixel);
    float3 mirrors = specular[pixel].rgb;

    if (onlyTheCoatMirrorsAt(pixel))
    {
        scatters += mirrors;
        mirrors = REFLECTED_BY_A_COAT;
    }

    return luminance(scattered * scatters + mirrored * mirrors)
        / max(luminance(scatters + mirrors), 1e-6);
}

public uint2 cellsOver(uint2 size)
{
    return (size + PIXELS_OF_A_CELL - 1) / PIXELS_OF_A_CELL;
}

public uint2 placeOf(int2 cell, uint rung, uint2 cells)
{
    int2 within = clamp(cell, int2(0), int2(cells) - 1);

    return uint2(within.x, uint(within.y) + rung * cells.y);
}

public uint indexOf(int2 cell, uint rung, uint2 cells)
{
    uint2 place = placeOf(cell, rung, cells);

    return place.y * cells.x + place.x;
}

public struct Corners
{
    public int2 cell;
    public float2 part;

    public static Corners about(float2 pixel)
    {
        float2 at = pixel / float(PIXELS_OF_A_CELL) - 0.5;
        Corners corners;

        corners.cell = int2(floor(at));
        corners.part = at - floor(at);

        return corners;
    }

    public float shareOf(int2 aside)
    {
        float2 near = lerp(1.0 - part, part, float2(aside));

        return near.x * near.y;
    }
};
