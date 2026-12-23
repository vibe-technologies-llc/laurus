implementing world;

public static const bool CODES_CUT = false;

public struct ByCode
{
    public static ByCode at(float3 place, uint first)
    {
        return {};
    }
};

public bool isCutByCode(Material material)
{
    return false;
}

public float alphaMetByCode(uint slot, uint triangle, float2 between)
{
    return 1.0;
}

public float alphaSeenByCode(uint slot, ByCode by, uint triangle)
{
    return 1.0;
}

void worksOut(
    Instance instance,
    Reached reached,
    Laying laying,
    Material material,
    inout Looks looks,
    inout Surface surface)
{
}

void baresWhatWorkedOut(Material material, inout Bared bared)
{
}
