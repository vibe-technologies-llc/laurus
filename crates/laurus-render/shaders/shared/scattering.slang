module scattering;

import generated.colour;
import generated.sheen;
import shared.chance;
import shared.shape;
import shared.world;

static const float SMOOTHEST = 0.002;
static const float LEAST_SHARE_OF_A_LOBE = 0.1;
static const float MOST_REFLECTED_BY_A_SOLID = 0.9;
public static const float SMOOTH_AS_A_MIRROR = 0.4;
public static const float NOT_TRACED = -1.0;
static const float WENT_THROUGH = -2.0;
static const float LEAST_OFTEN_EITHER_WAY = 0.25;
static const float SHARE_A_LEAF_SENDS_EVENLY = 0.25;
static const float MEAN_SHARE_OF_AN_EDGE = 1.0 / 21.0;

public struct Scattered
{
    public float3 toward;
    public float3 weight;
    public float density;
    public float spread;
    public bool passesThrough;
};

public struct Lobes
{
    public float3 from;
    public float3 normal;
    public float3 diffuse;
    public float3 specular;
    public float3 brightened;
    public float alpha;
    public float shareOfSpecular;
    public float reflected;
    public float through;
    public float oftenThrough;
    public float letsThrough;
    public float3 sheen;
    public float shareOfSheen;
    public float sheenNarrowed;
    public float sheenLeant;
};

struct Sheened
{
    float3 gives;
    float leaves;
    float narrowed;
    float leant;
};

public float luminance(float3 working)
{
    return dot(working, WORKING_LUMINANCE);
}

public float3 reflectedHead(float3 specular, float cosine)
{
    float away = saturate(1.0 - cosine);
    float squared = away * away;
    float edge = saturate(50.0 * dot(specular, float3(1.0 / 3.0)));

    return specular + (edge - specular) * (squared * squared * away);
}

public float reflectedFrom(float cosine, float index)
{
    float squared = (1.0 - cosine * cosine) / (index * index);

    if (squared >= 1.0)
    {
        return 1.0;
    }

    float beyond = sqrt(1.0 - squared);
    float across = (cosine - index * beyond) / (cosine + index * beyond);
    float along = (index * cosine - beyond) / (index * cosine + beyond);

    return (across * across + along * along) * 0.5;
}

public float indexOf(float reflected)
{
    float root = sqrt(min(reflected, MOST_REFLECTED_BY_A_SOLID));

    return (1.0 + root) / (1.0 - root);
}

float3 reflectedToward(Surface surface, float cosine)
{
    return surface.within
        ? float3(reflectedFrom(cosine, 1.0 / indexOf(surface.specular.g)))
        : surface.specular;
}

float lostAmongFacets(float alpha, float cosine)
{
    static const float3 SHUT = float3(-0.01051, 0.2127, 0.1614);
    static const float3 ROUGH = float3(0.06678, 0.06765, -0.186);
    static const float2 ROUGHER = float2(-0.0913, 0.6938);
    static const float ROUGHEST = 0.03685;

    float squared = alpha * alpha;
    float open = cosine / sqrt(squared + (1.0 - squared) * cosine * cosine);
    float3 opened = float3(1.0, open, open * open);
    float lost = dot(SHUT, opened) * (1.0 - open)
        + dot(ROUGH, opened) * alpha
        + (dot(ROUGHER, opened.xy) + ROUGHEST * alpha) * squared;
    float over = dot(float3(1.0, 0.03676, -0.792), opened)
        + dot(float2(-1.266, 1.324), opened.xy) * alpha
        + 0.542 * squared;

    return saturate(lost / over);
}

float reflectedAsAnEdge(float roughness, float cosine)
{
    float3 rougher = float3(1.0, roughness, roughness * roughness);
    float away = 1.0 - cosine;
    float reflected = dot(float3(0.9716, -1.255, 0.6043), rougher)
        + dot(float2(-1.191, 0.1101), rougher.xy) * cosine
        + 1.235 * cosine * cosine;
    float over = dot(float3(1.0, -0.1998, 6.618), rougher)
        + dot(float2(-0.7481, -11.76), rougher.xy) * cosine
        + 8.814 * cosine * cosine;

    return saturate(away * away * away * reflected / over);
}

float3 wholeOf(Surface surface, float cosine, out float3 brightened)
{
    float3 specular = reflectedToward(surface, cosine);
    float edge = saturate(50.0 * dot(specular, float3(1.0 / 3.0)));
    float lost = lostAmongFacets(max(surface.roughness * surface.roughness, SMOOTHEST), cosine);
    float once = 1.0 - lost;
    float ofAnEdge = min(reflectedAsAnEdge(surface.roughness, cosine), once);
    float3 fromAnyFacet = lerp(specular, float3(edge), MEAN_SHARE_OF_AN_EDGE);
    float leaves = sqrt(once);

    brightened = 1.0 + fromAnyFacet * (lost / leaves) / (1.0 - fromAnyFacet * (1.0 - leaves));

    return saturate((specular * (once - ofAnEdge) + edge * ofAnEdge) * brightened);
}

float4 poweredUpTo(float value)
{
    float squared = value * value;

    return float4(1.0, value, squared, squared * value);
}

public float leftBeneath(float3 sheen)
{
    return 1.0 - max(sheen.r, max(sheen.g, sheen.b));
}

Sheened sheenedBy(Surface surface, float cosine)
{
    Sheened sheened;

    sheened.gives = 0.0;
    sheened.leaves = 1.0;
    sheened.narrowed = 1.0;
    sheened.leant = 0.0;

    if (surface.sheen == 0)
    {
        return sheened;
    }

    float4 rougher = poweredUpTo(max(surface.roughnessOfTheSheen(), LEAST_ROUGHNESS_OF_A_SHEEN));
    float4 steeper = poweredUpTo(max(cosine, LEAST_COSINE_OF_A_SHEEN));

    sheened.gives = surface.colourOfTheSheen() * saturate(exp(dot(rougher, mul(GIVEN, steeper))));
    sheened.leaves = leftBeneath(sheened.gives);
    sheened.narrowed = dot(rougher, mul(NARROWED, steeper));
    sheened.leant = dot(rougher, mul(LEANT, steeper));

    return sheened;
}

public float farThrough(float far)
{
    return WENT_THROUGH - far;
}

public bool wentThrough(float far)
{
    return far <= WENT_THROUGH;
}

public float3 specularShareOf(Surface surface, float3 from)
{
    float3 brightened;

    if (surface.waved)
    {
        return max(lobesOf(surface, from).reflected, 1e-3);
    }

    float cosine = max(dot(surface.normal, from), 1e-3);

    return surface.transmission > 0.0
        ? float3(1.0)
        : max(wholeOf(surface, cosine, brightened) * sheenedBy(surface, cosine).leaves, 1e-3);
}

public float3 diffuseShareOf(Surface surface, float3 from)
{
    if (surface.waved)
    {
        Lobes lobes = lobesOf(surface, from);

        return max(lobes.through + luminance(lobes.diffuse), 1e-3);
    }

    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;
    float3 whole = wholeOf(surface, cosine, brightened);
    float3 scatters = surface.letsLightSeep()
        ? surface.diffuse + Seeping.of(surface.seeps).gives()
        : surface.diffuse;
    float3 diffused = scatters * (1.0 - whole) * (1.0 - surface.transmission);

    if (surface.sheen == 0)
    {
        return diffused;
    }

    Sheened sheened = sheenedBy(surface, cosine);

    return max(diffused * sheened.leaves + sheened.gives, 1e-3);
}

public float3 passedBeneath(Surface surface, float3 from)
{
    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;

    return (1.0 - wholeOf(surface, cosine, brightened)) * sheenedBy(surface, cosine).leaves;
}

public Lobes lobesOf(Surface surface, float3 from)
{
    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;
    float3 whole = wholeOf(surface, cosine, brightened);
    Lobes lobes;

    lobes.from = from;
    lobes.normal = surface.normal;
    lobes.letsThrough = surface.letsThrough;
    lobes.specular = reflectedToward(surface, cosine);
    lobes.brightened = brightened;
    lobes.diffuse = surface.diffuse * (1.0 - whole) * (1.0 - surface.transmission);
    lobes.alpha = max(surface.roughness * surface.roughness, SMOOTHEST);

    Sheened sheened = sheenedBy(surface, cosine);

    whole *= sheened.leaves;
    lobes.brightened *= sheened.leaves;
    lobes.diffuse *= sheened.leaves;
    lobes.sheen = sheened.gives;
    lobes.sheenNarrowed = sheened.narrowed;
    lobes.sheenLeant = sheened.leant;

    float once = lobes.alpha > SMOOTHEST
        ? whole.g
        : reflectedHead(lobes.specular, cosine).g * sheened.leaves;

    lobes.reflected = once;
    lobes.through = (1.0 - (surface.solid ? once : 2.0 * once / (1.0 + once))) * surface.transmission;
    lobes.oftenThrough = surface.waved && lobes.through > 0.0
        ? clamp(lobes.through, LEAST_OFTEN_EITHER_WAY, 1.0 - LEAST_OFTEN_EITHER_WAY)
        : lobes.through;

    float ofSpecular = luminance(whole);
    float ofDiffuse = luminance(lobes.diffuse);
    float together = ofSpecular + ofDiffuse;

    lobes.shareOfSpecular = together <= 0.0 || ofDiffuse <= 0.0
        ? 1.0
        : clamp(ofSpecular / together, LEAST_SHARE_OF_A_LOBE, 1.0 - LEAST_SHARE_OF_A_LOBE);

    float ofSheen = luminance(lobes.sheen);

    lobes.shareOfSheen = ofSheen > 0.0
        ? clamp(ofSheen / (ofSheen + together), LEAST_SHARE_OF_A_LOBE, 1.0 - LEAST_SHARE_OF_A_LOBE)
        : 0.0;

    return lobes;
}

float spread(float alpha, float cosine)
{
    float squared = alpha * alpha;
    float part = cosine * cosine * (squared - 1.0) + 1.0;

    return squared / (PI * part * part);
}

float shadowed(float alpha, float cosine)
{
    float squared = alpha * alpha;

    return 2.0 * cosine / (cosine + sqrt(squared + (1.0 - squared) * cosine * cosine));
}

public float3 specularOf(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = dot(lobes.normal, lobes.from);

    if (leaving <= 0.0 || arriving <= 0.0)
    {
        return 0.0;
    }

    float3 between = normalize(lobes.from + toward);
    float squared = lobes.alpha * lobes.alpha;
    float masked = 0.5 / (leaving * sqrt(squared + (1.0 - squared) * arriving * arriving)
        + arriving * sqrt(squared + (1.0 - squared) * leaving * leaving));

    return reflectedHead(lobes.specular, dot(between, toward)) * lobes.brightened
        * (spread(lobes.alpha, saturate(dot(lobes.normal, between))) * masked * leaving);
}

public float diffusedToward(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);

    return leaving * (leaving > 0.0 ? 1.0 - lobes.letsThrough : -lobes.letsThrough) / PI;
}

public float3 diffuseOf(Lobes lobes, float3 toward)
{
    return lobes.diffuse * diffusedToward(lobes, toward);
}

float densityOfTheSheen(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = dot(lobes.normal, lobes.from);

    if (lobes.shareOfSheen <= 0.0 || leaving <= 0.0)
    {
        return 0.0;
    }

    float narrowed = lobes.sheenNarrowed * lobes.sheenNarrowed;
    float steep = leaving * leaving;
    float across = dot(toward, lobes.from) - leaving * arriving;
    float reached = narrowed * (1.0 - steep)
        + 2.0 * lobes.sheenNarrowed * lobes.sheenLeant * leaving * across
        + lobes.sheenLeant * lobes.sheenLeant * saturate(1.0 - arriving * arriving) * steep
        + steep;

    return narrowed * leaving / (PI * reached * reached);
}

public float3 sheenOf(Lobes lobes, float3 toward)
{
    return lobes.shareOfSheen > 0.0 ? lobes.sheen * densityOfTheSheen(lobes, toward) : float3(0.0);
}

float3 sheenedToward(Lobes lobes, float2 two)
{
    float3 first;
    float3 second;

    across(lobes.normal, first, second);

    float2 from = float2(dot(lobes.from, first), dot(lobes.from, second));
    float around = 2.0 * PI * two.x;
    float out = sqrt(two.y);
    float height = sqrt(max(1.0 - two.y, 0.0));
    float2 aside = (float2(cos(around), sin(around)) * out - from * (lobes.sheenLeant * height))
        / lobes.sheenNarrowed;

    return normalize(first * aside.x + second * aside.y + lobes.normal * height);
}

float densityOfTheDiffused(Lobes lobes, float3 toward)
{
    float diffused = diffusedToward(lobes, toward);

    if (lobes.letsThrough <= 0.0)
    {
        return diffused;
    }

    float ofItsSide = dot(lobes.normal, toward) > 0.0 ? 1.0 - lobes.letsThrough : lobes.letsThrough;

    return lerp(diffused, ofItsSide / (2.0 * PI), SHARE_A_LEAF_SENDS_EVENLY);
}

float3 diffusedBy(Lobes lobes, float picked, float2 two)
{
    bool leavesBehind = picked < lobes.letsThrough;
    float left = leavesBehind
        ? picked / lobes.letsThrough
        : (picked - lobes.letsThrough) / (1.0 - lobes.letsThrough);
    bool isSentEvenly = lobes.letsThrough > 0.0 && left < SHARE_A_LEAF_SENDS_EVENLY;
    float height = isSentEvenly ? 1.0 - two.y : sqrt(max(1.0 - two.y, 0.0));
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.x;

    return turnedTo(
        leavesBehind ? -lobes.normal : lobes.normal,
        float3(out * cos(around), out * sin(around), height));
}

public float3 softOf(Lobes lobes, float3 toward)
{
    return diffuseOf(lobes, toward) + sheenOf(lobes, toward);
}

public float3 scatteredBy(Lobes lobes, float3 toward)
{
    return softOf(lobes, toward) + specularOf(lobes, toward);
}

public float densityOf(Lobes lobes, float3 toward)
{
    float beneath = densityBeneathTheSheen(lobes, toward);

    return lobes.shareOfSheen > 0.0
        ? lerp(beneath, densityOfTheSheen(lobes, toward), lobes.shareOfSheen)
        : beneath;
}

float densityBeneathTheSheen(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = max(dot(lobes.normal, lobes.from), 1e-4);
    float diffused = densityOfTheDiffused(lobes, toward);

    if (leaving <= 0.0)
    {
        return diffused * (1.0 - lobes.shareOfSpecular);
    }

    float3 between = normalize(lobes.from + toward);
    float visible = spread(lobes.alpha, saturate(dot(lobes.normal, between)))
        * shadowed(lobes.alpha, arriving) / (4.0 * arriving);

    return lerp(diffused, visible, lobes.shareOfSpecular) * (1.0 - lobes.oftenThrough);
}

float3 facet(float3 from, float alpha, float2 chance)
{
    float3 stretched = normalize(float3(from.xy * alpha, from.z));
    float around = 2.0 * PI * chance.x;
    float height = (1.0 - chance.y) * (1.0 + stretched.z) - stretched.z;
    float across = sqrt(saturate(1.0 - height * height));
    float3 halfway = float3(across * cos(around), across * sin(around), height) + stretched;

    return normalize(float3(halfway.xy * alpha, max(halfway.z, 1e-6)));
}

public float3 facetOf(Lobes lobes, float2 chance)
{
    float3 first;
    float3 second;

    across(lobes.normal, first, second);

    float3 from = float3(dot(lobes.from, first), dot(lobes.from, second), dot(lobes.from, lobes.normal));
    float3 between = facet(from, lobes.alpha, chance);

    return first * between.x + second * between.y + lobes.normal * between.z;
}

float3 throughAPane(Surface surface, Lobes lobes, float3 between)
{
    float3 mirrored = reflect(-lobes.from, between);
    float3 toward = mirrored - lobes.normal * (2.0 * dot(mirrored, lobes.normal));

    return dot(toward, surface.facing) < 0.0 ? normalize(toward) : -lobes.from;
}

float3 intoASolid(Surface surface, Lobes lobes, float3 between)
{
    float index = indexOf(surface.specular.g);
    float ratio = surface.within ? index : 1.0 / index;
    float3 tried[3] = { between, lobes.normal, surface.facing };

    for (uint one = 0; one < 3; one++)
    {
        float3 toward = refract(-lobes.from, tried[one], ratio);

        if (dot(toward, surface.facing) < 0.0)
        {
            return normalize(toward);
        }
    }

    return 0.0;
}

float spreadOf(float alpha)
{
    return alpha * 0.25 + (alpha > 0.1 ? 0.1 : 0.0);
}

public float3 passingInto(Surface surface, Lobes lobes, inout Chance chance)
{
    float3 between = lobes.alpha <= SMOOTHEST ? lobes.normal : facetOf(lobes, chance.two());

    return surface.solid ? intoASolid(surface, lobes, between) : throughAPane(surface, lobes, between);
}

public Scattered scattered(Surface surface, Lobes lobes, inout Chance chance)
{
    Scattered result;

    result.passesThrough = false;
    result.spread = lobes.alpha * 0.25 + 0.1;
    result.density = 1.0;

    if (lobes.through > 0.0 && chance.one() < lobes.oftenThrough)
    {
        bool clear = lobes.alpha <= SMOOTHEST;

        result.toward = passingInto(surface, lobes, chance);
        result.weight = any(result.toward != 0.0)
            ? surface.tintsWhatPasses() * (lobes.through / lobes.oftenThrough)
            : float3(0.0);
        result.spread = clear ? 0.0 : spreadOf(lobes.alpha);
        result.passesThrough = true;

        return result;
    }

    float picked = chance.one();
    float2 two = chance.two();
    bool sheens = picked < lobes.shareOfSheen;

    if (lobes.shareOfSheen > 0.0)
    {
        picked = saturate((picked - lobes.shareOfSheen) / (1.0 - lobes.shareOfSheen));
    }

    bool mirrors = !sheens && picked < lobes.shareOfSpecular;

    if (sheens)
    {
        result.toward = sheenedToward(lobes, two);
    }
    else if (mirrors)
    {
        result.toward = reflect(-lobes.from, facetOf(lobes, two));
        result.spread = spreadOf(lobes.alpha);
    }
    else
    {
        result.toward = diffusedBy(
            lobes,
            (picked - lobes.shareOfSpecular) / (1.0 - lobes.shareOfSpecular),
            two);
    }

    if (surface.within)
    {
        float share = mirrors ? lobes.shareOfSpecular : 1.0 - lobes.shareOfSpecular;

        result.toward -= surface.facing * (2.0 * min(dot(result.toward, surface.facing), 0.0));
        result.weight = (mirrors ? float3(lobes.reflected) : lobes.diffuse)
            / max(share * (1.0 - lobes.oftenThrough), 1e-6);

        return result;
    }

    float density = densityOf(lobes, result.toward);

    if (density <= 0.0 || !surface.mayReach(result.toward))
    {
        result.weight = 0.0;

        return result;
    }

    result.density = density;
    result.weight = scatteredBy(lobes, result.toward) / density;

    return result;
}
