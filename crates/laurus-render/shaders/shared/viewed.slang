module viewed;

import shared.surf;
import shared.swelling;

__include framing;

public static const uint MOST_MURKS = 16;
public static const uint MOST_PATCHES = 32;

public struct Murk
{
    public float3x4 withinFromWorld;
    public float3 colour;
    public float thickness;
    public float3 edges;
    public float forward;
    public uint isRound;
};

public struct Clouds
{
    public uint there;
    public uint retraced;
    public float base;
    public float thickness;
    public float lost;
    public float least;
    public float2 aslant;
    public float4 perMetre;
    public float2 overTheWeather;
    public float2 overTheWeatherAslant;
    public float2 overTheBillows;
    public float2 overTheWisps;
    public float2 overTheNearShade;
    public float2 overTheFarShade;
    public float2 shadesPerMetre;
    public float2 leans;
    public float steepness;
    public float2 drifted;
};

public struct Patch
{
    public float3x4 withinFromWorld;
    public float3 comesIn;
    public float wet;
    public float pools;
    public float lies;
};

public struct Weather
{
    public float2 eyeNear;
    public float2 eyeFar;
    public float3 eyeAmongPuddles;
    public float above;
    public float rain;
    public float wet;
    public float pools;
    public float puddles;
    public float lies;
    public float seconds;
    public uint things;
    public uint there;
    public float3 eyeAmongTracks;
    public uint tracks;
    public float3 toTheFlash;
    public float flash;
    public uint patches;
    public Patch patch[MOST_PATCHES];
};

public struct Frame
{
    public float4x4 clipFromWorld;
    public float4x4 clipFromWorldBefore;
    public float3 forward;
    public float exposure;
    public float3 rightward;
    public float exposureBefore;
    public float3 downward;
    public float angleOfAPixel;
    public float3 movedBy;
    public uint index;
    public float3 towardTheSun;
    public float cosineOfTheSun;
    public float solidAngleOfTheSun;
    public uint2 size;
    public float2 jitter;
    public uint lights;
    public uint firstLamp;
    public float3 eyeFromTheBoughs;
    public uint levelsOfTheBoughs;
    public uint bounces;
    public uint candidates;
    public float brightest;
    public uint turns;
    public uint2 shown;
    public uint2 sizeBefore;
    public float3 fogColour;
    public float fogThickness;
    public float eyeAboveTheFog;
    public float fogThinning;
    public float fogForward;
    public float aboveTheSea;
    public float radiusOfTheGround;
    public float dipOfTheHorizon;
    public uint sunShines;
    public float3 airLost;
    public float airThinning;
    public float hazeLost;
    public float hazeThinning;
    public float hazeGivesBack;
    public float forwardnessOfTheHaze;
    public float metresUnhazed;
    public float3 towardTheMoon;
    public float cosineOfTheMoon;
    public float3 towardWhatLightsTheMoon;
    public float sineOfTheMoon;
    public float3 moonlight;
    public float moonOverItsDisc;
    public float3 warmStar;
    public uint moonShines;
    public float3 coolStar;
    public uint showsStars;
    public float4 starsTurned;
    public float3 eyeFromTheDecals;
    public uint twigsOfTheDecals;
    public uint murks;
    public uint tellsOneIn;
    public float ticks;
    public Murk murk[MOST_MURKS];
    public Clouds clouds;
    public int2 ringsCell;
    public float2 ringsAside;
    public uint rings;
    public float4 waves[MOST_WAVES];
    public float4 rollers[MOST_ROLLERS];
    public float2 windward;
    public float gusts;
    public float partOfTheRound;
    public float2 rufflesAside;
    public float gusty;
    public uint panes;
    public uint skyPicture;
    public uint skyPictureFromAfar;
    public float brightnessOfThePicture;
    public float turnsOfThePicture;
    public uint sunIsOfThePicture;
    public uint sheens;
    public uint seeps;
    public uint polished;
    public uint isSeenStraightOn;
    public float3 sunOfThePicture;
    public Weather weather;
    public ForCodes forCodes;
};

[[vk::binding(0, 0)]] public ConstantBuffer<Frame> frame;

[vk::constant_id(4)] const bool KNOWS_NO_SHEEN = false;
[vk::constant_id(5)] const bool KNOWS_NOTHING_THAT_SEEPS = false;
[vk::constant_id(7)] const bool KNOWS_NOTHING_POLISHED = false;

public bool anyHasASheen()
{
    return !KNOWS_NO_SHEEN && frame.sheens != 0;
}

public bool anySeeps()
{
    return !KNOWS_NOTHING_THAT_SEEPS && frame.seeps != 0;
}

public bool anyIsPolished()
{
    return !KNOWS_NOTHING_POLISHED && frame.polished != 0;
}

public bool anyIsUncommon()
{
    return anyHasASheen() || anySeeps() || anyIsPolished();
}

public float aboveTheSea(float3 place)
{
    return frame.aboveTheSea + place.y + dot(place.xz, place.xz) / (2.0 * frame.radiusOfTheGround);
}

public float3 throughPixel(float2 at)
{
    float2 clip = at / float2(frame.size) * 2.0 - 1.0;

    return frame.forward + frame.rightward * clip.x + frame.downward * clip.y;
}

public float3 onTheScreen(float3 place)
{
    float ahead = dot(place, frame.forward);
    float2 clip = float2(
        dot(place, frame.rightward) / dot(frame.rightward, frame.rightward),
        dot(place, frame.downward) / dot(frame.downward, frame.downward)) / ahead;

    return float3((clip * 0.5 + 0.5) * float2(frame.size) + frame.jitter, 1.0 / ahead);
}

public float metresOfAShownPixel(float away)
{
    return away * frame.angleOfAPixel * float(frame.size.y) / float(frame.shown.y);
}

public float shownBy(float factor)
{
    return frame.index == 0 ? 1.0 : factor * frame.exposureBefore / frame.exposure;
}

uint placeOf(uint2 pixel)
{
    return frame.turns == 2 ? (pixel.x ^ pixel.y) & 1 : (pixel.x & 1) | ((pixel.y & 1) << 1);
}

uint2 oneOfFour(uint turn)
{
    uint now = turn % 4;

    return uint2(now & 1, now >> 1);
}

uint2 asideInFour()
{
    return oneOfFour(frame.index);
}

uint2 asideInFourApartFromTheJitter()
{
    return oneOfFour(frame.index + frame.index / 4);
}

public static const float PIXELS_TO_THE_ONE_OF_FOUR = 4.0;

public uint2 theOneOfFour(uint2 block)
{
    return min(block * 2 + asideInFourApartFromTheJitter(), frame.size - 1);
}

public bool isTheOneOfFour(uint2 pixel)
{
    return all((pixel & 1) == asideInFourApartFromTheJitter());
}

public uint2 pixelWhoseFogIsMet(uint2 thread)
{
    return min(thread * 2 + asideInFour(), frame.size - 1);
}

public bool metsTheFog(uint2 pixel)
{
    return all((pixel & 1) == asideInFour());
}

public static const uint TURNS_AROUND_THE_FOG = 4;

public bool fogLooksAround(uint2 thread)
{
    uint now = (frame.index / 4) % TURNS_AROUND_THE_FOG;

    return ((thread.x & 1) | ((thread.y & 1) << 1)) == now;
}

public bool hasItsTurn(uint2 pixel)
{
    return frame.turns == 1 || placeOf(pixel) == frame.index % frame.turns;
}

public uint2 pixelWhoseTurnItIs(uint2 thread)
{
    uint now = frame.index % frame.turns;

    switch (frame.turns)
    {
        case 1:
            return thread;
        case 2:
            return uint2(thread.x * 2 + ((thread.y ^ now) & 1), thread.y);
        default:
            return thread * 2 + uint2(now & 1, now >> 1);
    }
}
