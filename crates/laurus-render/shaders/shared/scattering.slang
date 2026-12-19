module scattering;

import generated.colour;
import shared.chance;
import shared.shape;
import shared.world;

static const float SMOOTHEST = 0.002;
static const float LEAST_SHARE_OF_A_LOBE = 0.1;
public static const float SMOOTH_AS_A_MIRROR = 0.4;
public static const float NOT_TRACED = -1.0;

public struct Scattered
{
    public float3 toward;
    public float3 weight;
    public float density;
    public bool straight;
    public bool passesThrough;
    public bool rough;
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

float2 wholeReflection(float roughness, float cosine)
{
    static const float4 FIRST = float4(-1.0, -0.0275, -0.572, 0.022);
    static const float4 SECOND = float4(1.0, 0.0425, 1.04, -0.04);

    float4 fitted = roughness * FIRST + SECOND;
    float bent = min(fitted.x * fitted.x, exp2(-9.28 * cosine)) * fitted.x + fitted.y;

    return float2(-1.04, 1.04) * bent + fitted.zw;
}

float3 wholeOf(Surface surface, float cosine, out float3 brightened)
{
    float2 fitted = wholeReflection(surface.roughness, cosine);
    float edge = saturate(50.0 * dot(surface.specular, float3(1.0 / 3.0)));
    float lost = max(fitted.x + fitted.y, 0.05);

    brightened = 1.0 + surface.specular * (1.0 / lost - 1.0);

    return saturate(saturate(surface.specular * fitted.x + edge * fitted.y) * brightened);
}

public float3 specularShareOf(Surface surface, float3 from)
{
    float3 brightened;

    return surface.transmission > 0.0
        ? float3(1.0)
        : max(wholeOf(surface, max(dot(surface.normal, from), 1e-3), brightened), 1e-3);
}

public float3 diffuseShareOf(Surface surface, float3 from)
{
    float3 brightened;
    float3 whole = wholeOf(surface, max(dot(surface.normal, from), 1e-3), brightened);

    return surface.diffuse * (1.0 - whole) * (1.0 - surface.transmission);
}

public Lobes lobesOf(Surface surface, float3 from)
{
    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;
    float3 whole = wholeOf(surface, cosine, brightened);
    Lobes lobes;

    lobes.from = from;
    lobes.normal = surface.normal;
    lobes.specular = surface.specular;
    lobes.brightened = brightened;
    lobes.diffuse = surface.diffuse * (1.0 - whole) * (1.0 - surface.transmission);
    lobes.alpha = max(surface.roughness * surface.roughness, SMOOTHEST);

    float ofSpecular = luminance(whole);
    float ofDiffuse = luminance(lobes.diffuse);
    float together = ofSpecular + ofDiffuse;

    lobes.shareOfSpecular = together <= 0.0 || ofDiffuse <= 0.0
        ? 1.0
        : clamp(ofSpecular / together, LEAST_SHARE_OF_A_LOBE, 1.0 - LEAST_SHARE_OF_A_LOBE);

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

public float3 diffuseOf(Lobes lobes, float3 toward)
{
    return lobes.diffuse * (max(dot(lobes.normal, toward), 0.0) / PI);
}

public float3 scatteredBy(Lobes lobes, float3 toward)
{
    return diffuseOf(lobes, toward) + specularOf(lobes, toward);
}

public float densityOf(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = max(dot(lobes.normal, lobes.from), 1e-4);

    if (leaving <= 0.0)
    {
        return 0.0;
    }

    float3 between = normalize(lobes.from + toward);
    float visible = spread(lobes.alpha, saturate(dot(lobes.normal, between)))
        * shadowed(lobes.alpha, arriving) / (4.0 * arriving);

    return lerp(leaving / PI, visible, lobes.shareOfSpecular);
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

public Scattered scattered(Surface surface, Lobes lobes, inout Chance chance)
{
    Scattered result;

    result.straight = false;
    result.passesThrough = false;
    result.rough = true;
    result.density = 1.0;

    if (surface.transmission > 0.0)
    {
        float once = reflectedHead(surface.specular, dot(surface.normal, lobes.from)).g;
        float through = (1.0 - 2.0 * once / (1.0 + once)) * surface.transmission;

        if (chance.one() < through)
        {
            result.toward = -lobes.from;
            result.weight = surface.diffuse;
            result.straight = true;
            result.passesThrough = true;

            return result;
        }

        result.density = 1.0 - through;
    }

    float still = result.density;
    float picked = chance.one();
    float2 two = chance.two();

    if (picked < lobes.shareOfSpecular)
    {
        float3 first;
        float3 second;

        across(lobes.normal, first, second);

        float3 from = float3(dot(lobes.from, first), dot(lobes.from, second), dot(lobes.from, lobes.normal));
        float3 between = facet(from, lobes.alpha, two);
        float3 toward = reflect(-from, between);

        result.toward = first * toward.x + second * toward.y + lobes.normal * toward.z;
        result.rough = lobes.alpha > 0.1;
    }
    else
    {
        float around = 2.0 * PI * two.x;
        float out = sqrt(two.y);

        result.toward = turnedTo(
            lobes.normal,
            float3(out * cos(around), out * sin(around), sqrt(max(1.0 - two.y, 0.0))));
    }

    float density = densityOf(lobes, result.toward);

    if (density <= 0.0 || !surface.mayReach(result.toward))
    {
        result.weight = 0.0;

        return result;
    }

    result.density = density * still;
    result.weight = scatteredBy(lobes, result.toward) / result.density;

    return result;
}
