package gravel;

import org.bukkit.Location;
import org.bukkit.TravelAgent;

public final class Portals implements TravelAgent {
    static final Portals AGENT = new Portals();
    private int search = 128;
    private int create = 16;
    private boolean creates = true;

    private Portals() {
    }

    @Override
    public TravelAgent setSearchRadius(int radius) {
        search = radius;

        return this;
    }

    @Override
    public int getSearchRadius() {
        return search;
    }

    @Override
    public TravelAgent setCreationRadius(int radius) {
        create = radius;

        return this;
    }

    @Override
    public int getCreationRadius() {
        return create;
    }

    @Override
    public boolean getCanCreatePortal() {
        return creates;
    }

    @Override
    public void setCanCreatePortal(boolean allowed) {
        creates = allowed;
    }

    @Override
    public Location findOrCreate(Location spot) {
        Location ret = findPortal(spot);
        if(ret == null) {
            createPortal(spot);
            ret = findPortal(spot);
        }

        return ret == null ? spot : ret;
    }

    @Override
    public Location findPortal(Location spot) {
        return Realm.locationFrom(Host.call("portal.find", Realm.write(spot)));
    }

    @Override
    public boolean createPortal(Location spot) {
        return Host.flag("portal.create", Realm.write(spot));
    }
}
