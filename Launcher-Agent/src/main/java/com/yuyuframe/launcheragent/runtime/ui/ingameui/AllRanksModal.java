package com.yuyuframe.launcheragent.runtime.ui.ingameui;

import com.yuyuframe.launcheragent.apigraphic.UiRenderer;
import com.yuyuframe.launcheragent.apigraphic.value.UiColor;
import com.yuyuframe.launcheragent.apigraphic.value.UiFont;
import com.yuyuframe.launcheragent.apigraphic.value.UiTheme;
import com.yuyuframe.launcheragent.apigraphic.widget.UiOverlay;
import com.yuyuframe.launcheragent.apigraphic.widget.UiOverlayStack;
import com.yuyuframe.launcheragent.apigraphic.widget.UiWidget;
import com.yuyuframe.launcheragent.base.log.LauncherLog;
import com.yuyuframe.launcheragent.runtime.i18n.Lang;
import com.yuyuframe.launcheragent.runtime.ui.MinecraftFont;
import com.yuyuframe.launcheragent.runtime.ui.ingameui.component.UiButton;
import com.yuyuframe.launcheragent.runtime.ui.ingameui.component.UiText;

import java.util.ArrayList;
import java.util.List;

import static com.yuyuframe.launcheragent.apigraphic.value.UiTheme.px;

/**
 * « Tous les rangs » : l'échelle entière, du Champion au Bois, chaque
 * matériau avec ses trois divisions (Champion n'en a qu'une). Le rang du
 * joueur dans le mode affiché est entouré. Pendant du bouton du même nom de
 * l'onglet Compétitif du launcher ({@code AllRanksModal.tsx}).
 */
public final class AllRanksModal implements UiOverlay {

    private static final float PANEL_W = 520f, ROW_H = 58f, ROW_GAP = 6f, PAD = 22f, HEAD_H = 74f, FOOT_H = 64f;

    /** Division du joueur, ou -1 s'il n'est pas encore classé. */
    private final int current;
    private final List<UiWidget> widgets = new ArrayList<UiWidget>();
    private float px0, py0, pw, ph;
    private int lastW = -1, lastH = -1;
    private float lastScale = -1f;

    public AllRanksModal(int currentDivision) {
        this.current = currentDivision;
    }

    @Override
    public boolean modal() { return true; }

    @Override
    public List<UiWidget> widgets() { return widgets; }

    /** Un clic hors de la fenêtre la ferme. */
    @Override
    public void click(double mouseX, double mouseY, int button, boolean doubleClick) {
        if (mouseX < px0 || mouseX > px0 + pw || mouseY < py0 || mouseY > py0 + ph) close();
    }

    private void close() {
        UiOverlayStack.active().close(this);
    }

    private void build(int vw, int vh) {
        widgets.clear();
        int rows = PvpRank.TIERS.length;
        pw = Math.min(px(PANEL_W), vw - px(40f));
        ph = Math.min(px(HEAD_H + FOOT_H) + rows * px(ROW_H) + (rows - 1) * px(ROW_GAP), vh - px(30f));
        px0 = (vw - pw) / 2f;
        py0 = (vh - ph) / 2f;
        float btnW = px(120f), btnH = px(30f);
        widgets.add(new UiButton(px0 + pw - px(PAD) - btnW, py0 + px(18f), btnW, btnH, "Fermer", this::close));
    }

    @Override
    public void draw(UiRenderer r, double mouseX, double mouseY, int vw, int vh, float appear) {
        if (vw != lastW || vh != lastH || UiTheme.UI_SCALE != lastScale) {
            build(vw, vh);
            lastW = vw;
            lastH = vh;
            lastScale = UiTheme.UI_SCALE;
        }
        r.pushLayer(appear, 0.96f + 0.04f * appear, px0 + pw / 2f, py0 + ph / 2f, 0f, 0f);
        try {
            r.drawShadow(px0, py0, px0 + pw, py0 + ph, UiTheme.RADIUS_MD, 24f, 0f, new UiColor(0, 0, 0, 140), vw, vh);
            r.drawGlassPanel(px0, py0, px0 + pw, py0 + ph, UiTheme.RADIUS_MD, UiTheme.GLASS_TINT,
                UiTheme.GLASS_STRENGTH_FIELD, UiTheme.PANEL_BG, UiTheme.GLASS_BORDER, Math.max(1f, px(1f)), vw, vh);

            float pad = px(PAD);
            float top = py0 + ph;
            float titleS = px(UiTheme.Text.LG);
            r.drawText(UiFont.BOLD, Lang.tr("Tous les rangs"), px0 + pad, top - pad - titleS * 20f,
                UiTheme.TEXT_PRIMARY, titleS, vw, vh);
            float s = px(UiTheme.Text.XS);
            String explain = current < 0
                ? Lang.tr("Termine tes duels de placement pour recevoir ton premier rang.")
                : Lang.tr("Chaque division se remplit en") + " " + PvpRank.DIVISION_POINTS + " RR.";
            r.drawText(UiFont.REGULAR, UiText.fit(UiFont.REGULAR, explain, pw - 2f * pad, s), px0 + pad,
                top - px(HEAD_H) + px(8f), UiTheme.TEXT_MUTED, s, vw, vh);

            float rowH = px(ROW_H), gap = px(ROW_GAP);
            float y = top - px(HEAD_H);
            UiFont pixel = MinecraftFont.accent(true);
            for (int tier = PvpRank.TIERS.length - 1; tier >= 0; tier--) {
                y -= rowH;
                int first = tier * PvpRank.DIVISIONS_PER_TIER;
                boolean champion = first >= PvpRank.CHAMPION;
                int[] divisions = champion ? new int[]{ PvpRank.CHAMPION } : new int[]{ first + 2, first + 1, first };
                UiColor color = PvpRank.color(first);
                boolean here = current >= 0 && PvpRank.tier(current) == tier;
                float radius = px(UiTheme.Space.S12);
                r.drawRoundedRect(px0 + pad, y, px0 + pw - pad, y + rowH, radius,
                    here ? color.withAlpha(0.14f) : new UiColor(255, 255, 255, 8), vw, vh);

                float nameS = px(UiTheme.Text.LG);
                String name = Lang.tr(PvpRank.TIERS[tier]);
                r.drawText(pixel, name, px0 + pad + px(UiTheme.Space.S16),
                    UiText.centeredBaseline(pixel, y, rowH, nameS), color, nameS, vw, vh);

                float badge = rowH - px(14f);
                float bx = px0 + pw - pad - px(UiTheme.Space.S12) - badge;
                for (int d : divisions) {
                    float by = y + (rowH - badge) / 2f;
                    boolean mine = d == current;
                    if (mine) {
                        float ring = px(3f);
                        r.drawRoundedRect(bx - ring, by - ring, bx + badge + ring, by + badge + ring, px(UiTheme.Space.S10),
                            color.withAlpha(0.45f), vw, vh);
                    }
                    PvpRank.flatBadge(r, d, bx, by, badge, 1f, vw, vh);
                    bx -= badge + px(UiTheme.Space.S10);
                }
                y -= gap;
            }

            for (UiWidget w : widgets) {
                try {
                    w.draw(r, mouseX, mouseY, vw, vh);
                } catch (Throwable t) {
                    LauncherLog.err("[AllRanksModal] dessin d'un widget : " + t);
                }
            }
        } finally {
            r.popLayer();
        }
    }
}
