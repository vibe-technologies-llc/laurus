import shared.buffered;
import shared.cells;
import shared.chance;
import shared.fog;
import shared.gleam;
import shared.harmonics;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.probes;
import shared.puffs;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.slots;
import shared.viewed;

public struct Bathing
{
    public Celling celling;
    public uint puffs;
    public uint isGathered;
    public uint fallingFrom;
};

static const uint TAPS = 4;
static const float TAPS_REACH = 0.5;
static const float STARTS_TOWARD_THE_LIGHT = 0.5;
static const uint TOWARD_THE_EYE = 0;
static const float LEAST_WORTH_A_RAY = 1e-3;
static const float LIES_AS_THIN_AS = 1e-3;

static bool isADrop = false;

[[vk::binding(20, 0)]] StructuredBuffer<Emitted> emitters;
[[vk::binding(21, 0)]] StructuredBuffer<Puff> puffs;
[[vk::binding(22, 0)]] StructuredBuffer<uint> line;
[[vk::binding(23, 0)]] RWStructuredBuffer<Bathed> bathed;
[[vk::binding(24, 0)]] StructuredBuffer<float4> harmonics;
[[vk::binding(27, 0)]] StructuredBuffer<Gleam> gleams;
[[vk::binding(29, 0)]] StructuredBuffer<uint> cells;
[[vk::push_constant]] Bathing bathing;

struct Faces
{
    float3 toward[LIGHTS_OF_A_PUFF];
    float3 light[LIGHTS_OF_A_PUFF];
    float through;

    static Faces of(Puff puff)
    {
        float3 right = rightOfTheView();
        float3 up = upOfTheView();
        Faces faces;

        faces.toward = { -normalize(puff.place), right, -right, up, -up };
        faces.light = { float3(0.0), float3(0.0), float3(0.0), float3(0.0), float3(0.0) };
        faces.through = (1.0 - puff.opacity) * 0.5;

        return faces;
    }

    static float softly(float cosine)
    {
        float half = saturate((1.0 + cosine) * 0.5);

        return half * half * half;
    }

    [mutating]
    void isLitFrom(float3 along, float3 light)
    {
        for (uint face = 0; face < LIGHTS_OF_A_PUFF; face++)
        {
            float cosine = dot(toward[face], along);

            this.light[face] += light * lerp(softly(cosine), softly(-cosine), through);
        }
    }
};

float3 reachingAPuff(Puff puff, float3 along, float far, inout Chance chance)
{
    if (isADrop)
    {
        return reaching(puff.place, along, far, chance);
    }

    float3 first;
    float3 second;
    float3 found = 0.0;

    across(along, first, second);

    for (uint tap = 0; tap < TAPS; tap++)
    {
        float2 aside = float2(tap & 1, tap >> 1) * 2.0 - 1.0;
        float3 from = puff.place
            + (along * STARTS_TOWARD_THE_LIGHT + (first * aside.x + second * aside.y) * TAPS_REACH) * puff.half;

        found += reaching(from, along, far, chance);
    }

    return found / float(TAPS);
}

float3 fromTheSun(Puff puff, inout Chance chance)
{
    float3 sunlight = sunlightAt(puff.place);

    return luminance(sunlight) > 0.0
        ? sunlight * reachingAPuff(puff, frame.towardTheSun, WITHOUT_END, chance)
        : float3(0.0);
}

void isLitByTheLamp(uint index, Puff puff, inout Faces faces, inout Chance chance)
{
    Gleam reach = gleams[index];
    Lamp lamp = lamps[index];
    float3 to = lamp.position - puff.place;
    float squared = dot(to, to);
    float past = squared * reach.overItsReachSquared;

    if (past >= 1.0 || squared <= 0.0)
    {
        return;
    }

    float far = sqrt(squared);
    float3 toward = to / far;
    float aimed = lamp.rootOfWhatIsSentToward(toward);
    float left = 1.0 - past * past;
    float nearest = lamp.radius * lamp.radius + puff.half * puff.half;
    float3 light = lamp.candela * (left * left * aimed * aimed / max(squared, nearest));

    if (lamp.hasAPattern() && aimed > 0.0)
    {
        light *= lamp.patternOn(Catching.inTheAir(puff.place, puff.half * 2.0));
    }

    if (luminance(light) <= LEAST_WORTH_A_RAY)
    {
        return;
    }

    float before = max(far * SHORT_OF_THE_LIGHT - lamp.radius - puff.half * STARTS_TOWARD_THE_LIGHT, 0.0);

    light *= before > 0.0 ? reachingAPuff(puff, toward, before, chance) : float3(1.0);
    faces.isLitFrom(toward, light);
}

void isLitByTheLamps(Puff puff, inout Faces faces, inout Chance chance)
{
    Celling celling = bathing.celling;

    if (celling.lamps == 0)
    {
        return;
    }

    float2 at = onScreen(mul(frame.clipFromWorld, float4(puff.place, 1.0)));
    uint2 pixel = uint2(clamp(at, float2(0.0), float2(frame.size) - 1.0));
    uint tile = cellOfTheTile(pixel);
    uint slice = cellOfTheSlice(celling.sliceAt(dot(puff.place, frame.forward)));

    for (uint some = 0; some < celling.wordsOfWords(); some++)
    {
        uint words = cells[celling.firstWordOfWordsOf(tile) + some]
            & cells[celling.firstWordOfWordsOf(slice) + some];

        while (words != 0)
        {
            uint word = some * WORDS_OF_A_WORD + firstbitlow(words);
            uint held = cells[celling.firstWordOf(tile) + word] & cells[celling.firstWordOf(slice) + word];

            words &= words - 1;

            while (held != 0)
            {
                isLitByTheLamp(word * LAMPS_OF_A_WORD + firstbitlow(held), puff, faces, chance);
                held &= held - 1;
            }
        }
    }
}

uint firstTermOf(Puff puff)
{
    return bathing.isGathered != 0 ? emitters[puff.emitter].slot * TERMS_KEPT_OF_AN_EMITTER : 0;
}

float3 aroundOn(uint first, float3 normal)
{
    Terms terms = Terms.toward(normal);
    float3 found = 0.0;

    for (uint term = 0; term < TERMS; term++)
    {
        found += harmonics[first + term].rgb * (terms.of[term] * cosineOfTheBand(bandOf(term)));
    }

    return max(found, 0.0);
}

struct Around
{
    float3 on[LIGHTS_OF_A_PUFF];
    float3 behind[LIGHTS_OF_A_PUFF];

    static Around gathered(uint first, Faces faces)
    {
        Around around;

        for (uint face = 0; face < LIGHTS_OF_A_PUFF; face++)
        {
            around.on[face] = aroundOn(first, faces.toward[face]);
            around.behind[face] = aroundOn(first, -faces.toward[face]);
        }

        return around;
    }

    static Around heard(float3 place, Faces faces)
    {
        Around around;

        for (uint face = 0; face < LIGHTS_OF_A_PUFF; face += face == 0 ? 1 : 2)
        {
            float3 toward = faces.toward[face];
            Asked asked = Asked.inTheAir(place, toward);

            asked.from = faces.toward[TOWARD_THE_EYE];
            asked.metresClear = length(place);

            Heard heard = heardAround(asked, frame.exposure);

            around.on[face] = heard.around * PI + aroundOn(0, toward) * heard.beyond;
            around.behind[face] = heard.behind * PI + aroundOn(0, -toward) * heard.beyond;

            if (face != TOWARD_THE_EYE)
            {
                around.on[face + 1] = around.behind[face];
                around.behind[face + 1] = around.on[face];
            }
        }

        return around;
    }

    static float3 meanInTheAir(uint first, float3 place, float3 along)
    {
        float3 gathered = meanGivenTheFirst(harmonics[first].rgb);

        if (bathing.isGathered != 0)
        {
            return gathered;
        }

        Heard heard = heardAround(Asked.inTheAir(place, along), frame.exposure);

        return (heard.around + heard.behind) * 0.5 + gathered * heard.beyond;
    }
};

float3 foggedLight(Met met, float3 along, float3 sun, float3 mean)
{
    return met.colour() * (sun * met.phase(dot(along, frame.towardTheSun)) + mean);
}

Bathed bathedIn<let MAY_LIE : bool>(Puff puff, uint number)
{
    bool lies = MAY_LIE && (puff.emitter & LIES) != 0;

    if (lies)
    {
        puff.emitter &= ~LIES;
        puff.half = LIES_AS_THIN_AS;
        puff.opacity = 1.0;
    }

    Chance chance = Chance.of(uint2(number, puff.emitter), 0, 12);
    Faces faces = Faces.of(puff);
    float3 sun = fromTheSun(puff, chance);
    uint first = firstTermOf(puff);

    faces.isLitFrom(frame.towardTheSun, sun);
    isLitByTheLamps(puff, faces, chance);

    float far = length(puff.place);
    float3 along = puff.place / far;
    Hazed hazed = hazedBefore(along, far);
    float3 passed = hazed.passed;
    float3 before = hazed.light;

    if (thereIsFog())
    {
        Met met = metInTheMiddle(0.0, along, far);
        float3 mean = Around.meanInTheAir(first, along * met.far, along);
        float3 fog = hazedBefore(along, met.far).over(foggedLight(met, along, sun, mean));

        passed *= 1.0 - met.share;
        before = before * (1.0 - met.share) + fog * met.share;
    }

    Around around = bathing.isGathered != 0
        ? Around.gathered(first, faces)
        : Around.heard(puff.place, faces);
    Bathed bath;

    for (uint face = 0; face < LIGHTS_OF_A_PUFF; face++)
    {
        float3 arriving = faces.light[face] + lerp(around.on[face], around.behind[face], faces.through);

        bath.lit[face] = sound(arriving * puff.colour / PI * passed, MOST_LIGHT);
    }

    bath.glow = sound(puff.glow * passed, MOST_LIGHT);
    bath.before = sound(before, MOST_LIGHT);

    return bath;
}

void bathes<let MAY_LIE : bool, let MAY_FALL : bool>(uint number)
{
    if (MAY_FALL)
    {
        isADrop = number >= bathing.fallingFrom;
    }

    if (number < bathing.puffs && line[number] != DEAD)
    {
        bathed[number] = bathedIn<MAY_LIE>(puffs[number], number);
    }
}

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    bathes<false, false>(numberOf(at) * SLOTS_OF_A_GROUP + thread);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void lyingMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    bathes<true, false>(numberOf(at) * SLOTS_OF_A_GROUP + thread);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void fallingMain(uint3 at : SV_GroupID, uint thread : SV_GroupIndex)
{
    bathes<true, true>(numberOf(at) * SLOTS_OF_A_GROUP + thread);
}
