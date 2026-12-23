implementing world;

static const uint CODED = 1 << 26;
static const float METRES_A_PLACE_IS_WRAPPED_AT = 8192.0;
static const float AS_GOOD_AS_ONE = 1e-4;

public struct Coded
{
    public uint4 rows;
    public uint beside;
    public uint cornersAt;
    public uint3 corners;
    public float2 between;
    public float4 spans;
    public float metres;
    public float2 at;
    public float4 reached;
    public float level;
    public float4 alongX;
    public float4 alongY;
    public float4 alongZ;
    public float3 fromTheEye;
    public float3 place;
    public float3 normal;
    public float4 tangent;
    public float seconds;
    public uint thing;
    public float3 colour;
    public float3 finish;
    public float3 leaned;
    public float4 glow;
};

static const float NOT_WORKED_OUT = -3e38;
static const float NOTHING_IS = -1e38;
static float reflectedByACode = NOT_WORKED_OUT;

float wrapped(float metres)
{
    return metres - METRES_A_PLACE_IS_WRAPPED_AT * round(metres / METRES_A_PLACE_IS_WRAPPED_AT);
}

void worksOut(
    Instance instance,
    Reached reached,
    Laying laying,
    Material material,
    inout Looks looks,
    inout Surface surface)
{
    if ((material.flags & CODED) == 0)
    {
        return;
    }

    float3 stands = frame.forCodes.eye + reached.place;
    Coded coded;

    coded.rows = uint4(uint3(material.absorbed), uint(material.reflected.x));
    coded.beside = laying.beside;
    coded.cornersAt = instance.corners;
    coded.corners = laying.corners;
    coded.between = laying.between;
    coded.spans = float4(laying.over, laying.under);
    coded.metres = laying.metresAcross;
    coded.at = laying.at;
    coded.reached = float4(laying.reach.over, laying.reach.under);
    coded.level = laying.reach.level;
    coded.alongX = instance.worldFromGrid[0];
    coded.alongY = instance.worldFromGrid[1];
    coded.alongZ = instance.worldFromGrid[2];
    coded.fromTheEye = reached.place;
    coded.place = float3(wrapped(stands.x), wrapped(stands.y), wrapped(stands.z));
    coded.normal = reached.normal;
    coded.tangent = float4(reached.tangent, reached.handed);
    coded.seconds = frame.forCodes.seconds;
    coded.thing = instance.thing;
    coded.colour = 0.0;
    coded.finish = float3(0.0, 1.0, 1.0);
    coded.leaned = reached.normal;
    coded.glow = float4(float3(0.0), NOT_WORKED_OUT);
    reflectedByACode = NOT_WORKED_OUT;
    CallShader(material.ground, coded);

    if (coded.glow.w < NOTHING_IS)
    {
        return;
    }

    float3 colour = coded.colour;
    float3 leaned = coded.leaned;
    float4 glow = coded.glow;
    float metalness = saturate(coded.finish.x);
    float open = saturate(coded.finish.z);
    float bent = dot(leaned, leaned);

    looks.diffuse = saturate(working(colour * (1.0 - metalness), IN_BT709)) * open;
    looks.specular = saturate(working(lerp(float3(glow.w), colour, metalness), IN_BT709)) * open;
    looks.roughness = saturate(coded.finish.y);
    looks.metalness = metalness;
    reflectedByACode = saturate(glow.w);
    surface.glow = max(working(glow.rgb, IN_BT709), 0.0) * frame.exposure;

    if (!all(isfinite(surface.glow)))
    {
        surface.glow = 0.0;
    }

    if (!isfinite(bent) || bent < 1e-12)
    {
        surface.normal = reached.normal;
    }
    else
    {
        surface.normal = abs(bent - 1.0) < AS_GOOD_AS_ONE ? leaned : leaned / sqrt(bent);
    }
}

void baresWhatWorkedOut(Material material, inout Bared bared)
{
    if ((material.flags & CODED) != 0 && reflectedByACode > NOTHING_IS)
    {
        bared.reflects = reflectedByACode;
    }
}
