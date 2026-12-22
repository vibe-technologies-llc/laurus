module slots;

public static const uint SLOTS_OF_A_GROUP = 64;
public static const uint GROUPS_OF_A_BLOCK = 64;

public static const uint GROUPS_ACROSS = 1024;

public uint numberOf(uint3 group)
{
    return group.y * GROUPS_ACROSS + group.x;
}
