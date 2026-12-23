static const float METRES_A_PLACE_IS_WRAPPED_AT = 8192.0;
public static const float WHOLLY_THERE = 1.0;
static const float NOT_WORKED_OUT = -3e38;
static const uint CODED = 1 << 26;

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

bool isCutBy(Material material)
{
    return (material.flags & (CODED | CUT_BY_CODE)) == (CODED | CUT_BY_CODE);
}

float wrapped(float metres)
{
    return metres - METRES_A_PLACE_IS_WRAPPED_AT * round(metres / METRES_A_PLACE_IS_WRAPPED_AT);
}

public Coded codedAt(Instance instance, Reached reached, Laying laying, Material material)
{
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

    return coded;
}

public Coded codedWhereMet(Instance instance, Material material, uint triangle, float2 between)
{
    uint3 corners = cornersOf(instance, triangle);
    Reached reached = reachedIn(instance, triangleAmong(instance, corners), between);
    Reach reach;

    reach.over = 0.0;
    reach.under = 0.0;
    reach.level = 0.0;

    return codedAt(instance, reached, Laying.among(instance, corners, between, reached.at, reach), material);
}
