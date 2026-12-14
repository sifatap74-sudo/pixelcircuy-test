import assert from 'node:assert/strict';
import { BreadboardKind } from '../src/core/breadboard';
import { ComponentCatalog } from '../src/core/catalog';
import { Rotation } from '../src/core/coord';
import { StressLevel, computeComponentStressThermal } from '../src/core/electrical';
import { worldPinPosExact } from '../src/core/geometry';
import { compileNetlist } from '../src/core/netlist';
import { deserializeTopology, serializeTopology } from '../src/core/persistence';
import {
  ComponentId,
  Endpoint,
  TopologyStore,
  WireColor,
  componentFootprint,
  componentPinWorldPos,
} from '../src/core/topology';
import { applyVariantThermal, getComponentVariant, variantIndexById, variantsForDef } from '../src/core/variants';
import { IsoCamera } from '../src/render/iso';
import { drawComponentSprite } from '../src/render/sprites';
import { solveDc } from '../src/sim/dc';
import { SolverWorkspace } from '../src/sim/linear';
import { CIRCUIT_PRESETS } from '../src/sim/presets';
import { TransientEngine, advanceComponentDamage } from '../src/sim/transient';

function term(component: ComponentId, pin: number): Endpoint {
  return { kind: 'Terminal', terminal: { component, pin } };
}

function wire(t: TopologyStore, a: Endpoint, b: Endpoint, color: WireColor = WireColor.Signal): void {
  t.addWire(a, b, [], color);
}

function addSource(t: TopologyStore, voltage: number, x = -6, y = 0, rInt = 0.01, iLimit = 50): ComponentId {
  const s = t.addComponent('dc_source', { x, y }, Rotation.Deg0);
  t.setComponentParam(s, 'voltage', voltage);
  t.setComponentParam(s, 'r_internal', rInt);
  t.setComponentParam(s, 'i_limit', iLimit);
  return s;
}

function solveTopo(t: TopologyStore) {
  const nl = compileNetlist(t);
  const ws = new SolverWorkspace();
  const sol = solveDc(t, nl, ws);
  assert.equal(sol.converged, true, 'DC/NR solver failed to converge');
  return { nl, ws, sol };
}

// -----------------------------------------------------------------------------
// 1. BJT TESTS (Polarity, Regions, hFE(Ic, T), Darlington, Ratings)
// -----------------------------------------------------------------------------
function testBjtNpnVsPnpAndRegions(): void {
  // NPN PN2222A: Cutoff -> Active -> Saturation
  {
    const idx = variantIndexById('bjt_npn', 'npn_pn2222a')!;
    assert.notEqual(idx, null);

    // Cutoff (Vbb = 0V)
    const tCut = new TopologyStore();
    const gnd = tCut.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(tCut, 9.0, -4, 0);
    const vbb = addSource(tCut, 0.0, -4, 3);
    const rb = tCut.addComponent('resistor', { x: 0, y: 3 });
    tCut.setComponentParam(rb, 'resistance', 10_000);
    const rc = tCut.addComponent('resistor', { x: 4, y: 0 });
    tCut.setComponentParam(rc, 'resistance', 1000);
    const q = tCut.addComponent('bjt_npn', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);

    wire(tCut, term(vcc, 1), term(gnd, 1));
    wire(tCut, term(vbb, 1), term(gnd, 1));
    wire(tCut, term(vcc, 2), term(rc, 1));
    wire(tCut, term(rc, 2), term(q, 2)); // C
    wire(tCut, term(vbb, 2), term(rb, 1));
    wire(tCut, term(rb, 2), term(q, 1)); // B
    wire(tCut, term(q, 3), term(gnd, 1)); // E

    const rCut = solveTopo(tCut).sol.componentReadings.get(q)!;
    assert.equal(rCut.transistorState?.region, 'Cutoff');
    assert.ok(Math.abs(rCut.transistorState?.icOrId ?? 1) < 1e-6, `Expected cutoff Ic < 1uA, got ${rCut.transistorState?.icOrId}`);

    // Active (Vbb = 5V, Rb = 470k -> Ib ~ 9 uA, Rc = 1k, Ic ~ 1.2 mA, Vce ~ 7.8 V)
    tCut.setComponentParam(vbb, 'voltage', 5.0);
    tCut.setComponentParam(rb, 'resistance', 470_000);
    const rAct = solveTopo(tCut).sol.componentReadings.get(q)!;
    assert.equal(rAct.transistorState?.region, 'Active');
    assert.ok((rAct.transistorState?.icOrId ?? 0) > 5e-4 && (rAct.transistorState?.icOrId ?? 0) < 4e-3);
    assert.ok((rAct.transistorState?.vceOrVds ?? 0) > 2.0, `Expected Active Vce > 2V, got ${rAct.transistorState?.vceOrVds}`);
    assert.ok((rAct.transistorState?.vbeOrVgs ?? 0) > 0.55 && (rAct.transistorState?.vbeOrVgs ?? 0) < 0.85);

    // Saturation (Vbb = 5V, Rb = 1k -> Ib ~ 4.2 mA, Rc = 100 -> Ic ~ 88 mA, Vce(sat) < 0.25 V)
    tCut.setComponentParam(rb, 'resistance', 1000);
    tCut.setComponentParam(rc, 'resistance', 100);
    const rSat = solveTopo(tCut).sol.componentReadings.get(q)!;
    assert.equal(rSat.transistorState?.region, 'Saturation');
    assert.ok((rSat.transistorState?.vceOrVds ?? 1) > 0.02 && (rSat.transistorState?.vceOrVds ?? 1) < 0.30, `Expected NPN Vce(sat) < 0.30V, got ${rSat.transistorState?.vceOrVds}`);
    assert.ok((rSat.transistorState?.icOrId ?? 0) > 0.08);
  }

  // PNP BC557B high-side switch (E to +9V, C through 1k to GND, B pulled toward GND via Rb)
  {
    const idx = variantIndexById('bjt_pnp', 'pnp_bc557b')!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(t, 9.0, -4, 0);
    const vCtrl = addSource(t, 9.0, -4, 3); // 9V = OFF, 5V = Active, 0V = Sat
    const rb = t.addComponent('resistor', { x: 0, y: 3 });
    t.setComponentParam(rb, 'resistance', 470_000);
    const rc = t.addComponent('resistor', { x: 4, y: 6 });
    t.setComponentParam(rc, 'resistance', 1000);
    const q = t.addComponent('bjt_pnp', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);

    wire(t, term(vcc, 1), term(gnd, 1));
    wire(t, term(vCtrl, 1), term(gnd, 1));
    wire(t, term(vcc, 2), term(q, 3)); // E at +9V
    wire(t, term(q, 2), term(rc, 1)); // C -> Rc -> GND
    wire(t, term(rc, 2), term(gnd, 1));
    wire(t, term(vCtrl, 2), term(rb, 1));
    wire(t, term(rb, 2), term(q, 1)); // B

    // Cutoff when Vb == Ve (9V)
    const rCut = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rCut.transistorState?.region, 'Cutoff');
    assert.ok(Math.abs(rCut.transistorState?.icOrId ?? 1) < 1e-6);

    // Active when VCtrl = 5V (Veb ~ 0.65V, Ib ~ -7.1 uA, Ic < 0 leaving C!)
    t.setComponentParam(vCtrl, 'voltage', 5.0);
    const rAct = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rAct.transistorState?.region, 'Active');
    assert.ok((rAct.transistorState?.icOrId ?? 0) < -5e-4, `Expected negative Ic leaving PNP collector, got ${rAct.transistorState?.icOrId}`);
    assert.ok((rAct.transistorState?.ibOrIg ?? 0) < 0, `Expected negative Ib leaving PNP base, got ${rAct.transistorState?.ibOrIg}`);
    assert.ok((rAct.transistorState?.vbeOrVgs ?? 0) < -0.5);

    // Saturation when VCtrl = 0V, Rb = 4.7k
    t.setComponentParam(vCtrl, 'voltage', 0.0);
    t.setComponentParam(rb, 'resistance', 4700);
    const rSat = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rSat.transistorState?.region, 'Saturation');
    assert.ok(Math.abs(rSat.transistorState?.vceOrVds ?? 1) < 0.30);
    assert.ok((rSat.transistorState?.icOrId ?? 0) < -8e-3);
  }
}

function testBjtHfeCurrentAndTempDependence(): void {
  // BC547B active mode: check that hFE(Ic, T) is NOT fixed at one constant across current & temperature
  const idx = variantIndexById('bjt_npn', 'npn_bc547b')!;
  const makeTest = (rbOhms: number, tempC: number) => {
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(t, 12.0, -4, 0);
    const vbb = addSource(t, 5.0, -4, 3);
    const rb = t.addComponent('resistor', { x: 0, y: 3 });
    t.setComponentParam(rb, 'resistance', rbOhms);
    const rc = t.addComponent('resistor', { x: 4, y: 0 });
    t.setComponentParam(rc, 'resistance', 20);
    const q = t.addComponent('bjt_npn', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    t.getComponent(q)!.tempC = tempC;
    wire(t, term(vcc, 1), term(gnd, 1));
    wire(t, term(vbb, 1), term(gnd, 1));
    wire(t, term(vcc, 2), term(rc, 1));
    wire(t, term(rc, 2), term(q, 2));
    wire(t, term(vbb, 2), term(rb, 1));
    wire(t, term(rb, 2), term(q, 1));
    wire(t, term(q, 3), term(gnd, 1));
    return solveTopo(t).sol.componentReadings.get(q)!.transistorState!;
  };

  const sLow = makeTest(20_000_000, 25); // ultra-low ~0.2 uA Ib -> ~0.04 mA Ic (well below 2 mA test)
  const sNom = makeTest(500_000, 25); // ~8.6 uA Ib -> ~2.5 mA Ic (near test Ic)
  const sHigh = makeTest(5000, 25); // ~0.86 mA Ib -> ~90 mA+ Ic (near Kirk high-current rolloff)
  const sHot = makeTest(500_000, 100); // hot @ 100C

  assert.ok(sNom.effectiveBetaOrRds > sLow.effectiveBetaOrRds, `Expected hFE at 2 mA (${sNom.effectiveBetaOrRds}) > ultra-low current (${sLow.effectiveBetaOrRds})`);
  assert.ok(sNom.effectiveBetaOrRds > sHigh.effectiveBetaOrRds, `Expected Kirk rolloff near Icmax (${sHigh.effectiveBetaOrRds}) < nominal (${sNom.effectiveBetaOrRds})`);
  assert.ok(sHot.effectiveBetaOrRds > sNom.effectiveBetaOrRds, `Expected higher hFE at 100C (${sHot.effectiveBetaOrRds}) > 25C (${sNom.effectiveBetaOrRds})`);
}

function testBjtDarlingtonVsDiscreteAndRatings(): void {
  // Compare TIP120 (Darlington NPN) vs PN2222A (Discrete NPN)
  const makeSwitch = (variantId: string, rcOhms: number, rbOhms: number) => {
    const idx = variantIndexById('bjt_npn', variantId)!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(t, 12.0, -4, 0);
    const vbb = addSource(t, 5.0, -4, 3);
    const rb = t.addComponent('resistor', { x: 0, y: 3 });
    t.setComponentParam(rb, 'resistance', rbOhms);
    const rc = t.addComponent('resistor', { x: 4, y: 0 });
    t.setComponentParam(rc, 'resistance', rcOhms);
    const q = t.addComponent('bjt_npn', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    wire(t, term(vcc, 1), term(gnd, 1));
    wire(t, term(vbb, 1), term(gnd, 1));
    wire(t, term(vcc, 2), term(rc, 1));
    wire(t, term(rc, 2), term(q, 2));
    wire(t, term(vbb, 2), term(rb, 1));
    wire(t, term(rb, 2), term(q, 1));
    wire(t, term(q, 3), term(gnd, 1));
    return solveTopo(t).sol.componentReadings.get(q)!;
  };

  // Drive at 1000 Ohm Rb, 5 Ohm load (~2.1 A on TIP120 saturation)
  const rTip = makeSwitch('npn_tip120', 5.0, 1000);
  const r2222 = makeSwitch('npn_pn2222a', 100.0, 1000);
  assert.ok((rTip.transistorState?.vbeOrVgs ?? 0) > 1.25, `Expected TIP120 twin-junction Vbe > 1.25V, got ${rTip.transistorState?.vbeOrVgs}`);
  assert.ok((r2222.transistorState?.vbeOrVgs ?? 1) < 0.90, `Expected PN2222A single-junction Vbe < 0.90V, got ${r2222.transistorState?.vbeOrVgs}`);
  assert.ok((rTip.transistorState?.vceOrVds ?? 0) > 0.75, `Expected TIP120 saturated Vce > 0.75V, got ${rTip.transistorState?.vceOrVds}`);
  assert.ok((r2222.transistorState?.vceOrVds ?? 1) < 0.28, `Expected PN2222A saturated Vce < 0.28V, got ${r2222.transistorState?.vceOrVds}`);

  // Integrated 8.12 kOhm B-E shunt resistor check on TIP120 with weak 5V through 100k -> Vb < 0.5V (pulled down below Darlington turn-on!)
  const rShunt = makeSwitch('npn_tip120', 100.0, 100_000);
  assert.equal(rShunt.transistorState?.region, 'Cutoff', '8.12k B-E shunt should keep TIP120 in cutoff under weak 100k/5V leakage');
  assert.ok((rShunt.transistorState?.vbeOrVgs ?? 1) < 0.5, `Expected B-E shunt divider < 0.5V, got ${rShunt.transistorState?.vbeOrVgs}`);

  // PNP Darlington TIP125 check
  {
    const idx125 = variantIndexById('bjt_pnp', 'pnp_tip125')!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(t, 12.0, -4, 0);
    const rb = t.addComponent('resistor', { x: 0, y: 3 });
    t.setComponentParam(rb, 'resistance', 1000);
    const rc = t.addComponent('resistor', { x: 4, y: 6 });
    t.setComponentParam(rc, 'resistance', 10);
    const q = t.addComponent('bjt_pnp', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx125);
    wire(t, term(vcc, 1), term(gnd, 1));
    wire(t, term(vcc, 2), term(q, 3)); // E
    wire(t, term(q, 2), term(rc, 1)); // C
    wire(t, term(rc, 2), term(gnd, 1));
    wire(t, term(q, 1), term(rb, 1)); // B pulled to GND
    wire(t, term(rb, 2), term(gnd, 1));
    const r = solveTopo(t).sol.componentReadings.get(q)!;
    assert.ok((r.transistorState?.vbeOrVgs ?? 0) < -1.25, `Expected TIP125 Vbe < -1.25V, got ${r.transistorState?.vbeOrVgs}`);
    assert.ok(Math.abs(r.transistorState?.vceOrVds ?? 0) > 0.75, `Expected TIP125 |Vce(sat)| > 0.75V, got ${r.transistorState?.vceOrVds}`);
  }

  // Device-specific ratings: 40V Vce on BC548B (Vceo_max=30V) overloads while BC547B (Vceo_max=45V) stays safe
  const testVoltageRating = (variantId: string, vSupply: number) => {
    const idx = variantIndexById('bjt_npn', variantId)!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vcc = addSource(t, vSupply, -4, 0);
    const rc = t.addComponent('resistor', { x: 4, y: 0 });
    t.setComponentParam(rc, 'resistance', 10_000);
    const rb = t.addComponent('resistor', { x: 0, y: 3 });
    t.setComponentParam(rb, 'resistance', 1_000_000);
    const q = t.addComponent('bjt_npn', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    wire(t, term(vcc, 1), term(gnd, 1));
    wire(t, term(vcc, 2), term(rc, 1));
    wire(t, term(rc, 2), term(q, 2));
    wire(t, term(q, 1), term(rb, 1));
    wire(t, term(rb, 2), term(gnd, 1));
    wire(t, term(q, 3), term(gnd, 1));
    return solveTopo(t).sol.componentReadings.get(q)!;
  };
  assert.equal(testVoltageRating('npn_bc548b', 40).overCurrentLimit, true, 'BC548B (30V max) should flag 40V Vce overload');
  assert.equal(testVoltageRating('npn_bc547b', 40).overCurrentLimit, false, 'BC547B (45V max) should survive 40V Vce');
}

// -----------------------------------------------------------------------------
// 2. MOSFET TESTS (Polarity, Body Diode, Gate Drive vs Vth, Vgs_max, Ciss)
// -----------------------------------------------------------------------------
function testMosfetPolarityAndBodyDiode(): void {
  // N-channel IRFZ44N: Gate=0 blocks forward (D=+12V, S=0V); conducts S->D body diode if S=+5V, D=0V
  {
    const idx = variantIndexById('mosfet_n', 'fet_irfz44n')!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vdd = addSource(t, 12.0, -4, 0);
    const vg = addSource(t, 0.0, -4, 3);
    const rLoad = t.addComponent('resistor', { x: 4, y: 0 });
    t.setComponentParam(rLoad, 'resistance', 10.0);
    const q = t.addComponent('mosfet_n', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);

    wire(t, term(vdd, 1), term(gnd, 1));
    wire(t, term(vg, 1), term(gnd, 1));
    wire(t, term(vdd, 2), term(rLoad, 1));
    wire(t, term(rLoad, 2), term(q, 2)); // D
    wire(t, term(q, 3), term(gnd, 1)); // S
    wire(t, term(vg, 2), term(q, 1)); // G

    const rOff = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rOff.transistorState?.region, 'Cutoff');
    assert.ok(Math.abs(rOff.transistorState?.icOrId ?? 1) < 1e-6);

    // Turn ON at 10V
    t.setComponentParam(vg, 'voltage', 10.0);
    const rOn = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rOn.transistorState?.region, 'Triode (Ohmic)');
    assert.ok((rOn.transistorState?.icOrId ?? 0) > 1.15); // ~1.2 A

    // Body diode orientation S -> D with gate shorted to S (Vgs = 0):
    const tBd = new TopologyStore();
    const g2 = tBd.addComponent('ground', { x: 0, y: 6 });
    const vsSrc = addSource(tBd, 5.0, -4, 0);
    const rLim = tBd.addComponent('resistor', { x: 4, y: 0 });
    tBd.setComponentParam(rLim, 'resistance', 100);
    const q2 = tBd.addComponent('mosfet_n', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    wire(tBd, term(vsSrc, 1), term(g2, 1));
    wire(tBd, term(vsSrc, 2), term(q2, 3)); // S = +5V
    wire(tBd, term(vsSrc, 2), term(q2, 1)); // G = S (Vgs = 0!)
    wire(tBd, term(q2, 2), term(rLim, 1)); // D -> R -> GND
    wire(tBd, term(rLim, 2), term(g2, 1));
    const rBd = solveTopo(tBd).sol.componentReadings.get(q2)!;
    assert.equal(rBd.transistorState?.region, 'Body Diode');
    assert.ok((rBd.transistorState?.icOrId ?? 0) < -0.03, `Expected N-MOS body diode current S->D (Id < 0), got ${rBd.transistorState?.icOrId}`);
    assert.ok((rBd.transistorState?.vceOrVds ?? 0) < -0.6 && (rBd.transistorState?.vceOrVds ?? 0) > -1.3);
  }

  // P-channel IRF9540N: high-side switch (S=+12V, D->10 Ohm->GND); turns ON at Vg=2V (Vgs=-10V), body diode D->S
  {
    const idx = variantIndexById('mosfet_p', 'fet_irf9540n')!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vdd = addSource(t, 12.0, -4, 0);
    const vg = addSource(t, 12.0, -4, 3); // 12V => Vgs=0 (OFF)
    const rLoad = t.addComponent('resistor', { x: 4, y: 6 });
    t.setComponentParam(rLoad, 'resistance', 10.0);
    const q = t.addComponent('mosfet_p', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);

    wire(t, term(vdd, 1), term(gnd, 1));
    wire(t, term(vg, 1), term(gnd, 1));
    wire(t, term(vdd, 2), term(q, 3)); // S = +12V
    wire(t, term(q, 2), term(rLoad, 1)); // D -> R -> GND
    wire(t, term(rLoad, 2), term(gnd, 1));
    wire(t, term(vg, 2), term(q, 1)); // G

    const rOff = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rOff.transistorState?.region, 'Cutoff');
    assert.ok(Math.abs(rOff.transistorState?.icOrId ?? 1) < 1e-6);

    t.setComponentParam(vg, 'voltage', 2.0); // Vgs = -10V
    const rOn = solveTopo(t).sol.componentReadings.get(q)!;
    assert.equal(rOn.transistorState?.region, 'Triode (Ohmic)');
    assert.ok((rOn.transistorState?.icOrId ?? 0) < -1.1, `Expected P-FET current leaving drain (Id < -1.1A), got ${rOn.transistorState?.icOrId}`);

    // Body diode D -> S with Vgs = 0 (D=+5V, S->100->GND, G=S)
    const tBd = new TopologyStore();
    const g2 = tBd.addComponent('ground', { x: 0, y: 6 });
    const vdSrc = addSource(tBd, 5.0, -4, 0);
    const rLim = tBd.addComponent('resistor', { x: 4, y: 6 });
    tBd.setComponentParam(rLim, 'resistance', 100);
    const q2 = tBd.addComponent('mosfet_p', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    wire(tBd, term(vdSrc, 1), term(g2, 1));
    wire(tBd, term(vdSrc, 2), term(q2, 2)); // D = +5V
    wire(tBd, term(q2, 3), term(rLim, 1)); // S -> R -> GND
    wire(tBd, term(rLim, 2), term(g2, 1));
    wire(tBd, term(q2, 1), term(q2, 3)); // G = S (Vgs = 0)
    const rBd = solveTopo(tBd).sol.componentReadings.get(q2)!;
    assert.equal(rBd.transistorState?.region, 'Body Diode');
    assert.ok((rBd.transistorState?.icOrId ?? 0) > 0.03, `Expected P-MOS body diode current D->S (Id > 0), got ${rBd.transistorState?.icOrId}`);
  }
}

function testMosfetGateDriveVthAndVgsMax(): void {
  const driveTest = (defId: string, variantId: string, vgsDrive: number, vddVolts = 12.0, rLoadOhms = 1.5) => {
    const idx = variantIndexById(defId, variantId)!;
    const t = new TopologyStore();
    const gnd = t.addComponent('ground', { x: 0, y: 6 });
    const vdd = addSource(t, vddVolts, -4, 0);
    const rLoad = t.addComponent('resistor', { x: 4, y: 0 });
    t.setComponentParam(rLoad, 'resistance', rLoadOhms);
    const q = t.addComponent(defId, { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);
    const isN = defId === 'mosfet_n';

    wire(t, term(vdd, 1), term(gnd, 1));
    if (isN) {
      const vg = addSource(t, vgsDrive, -4, 3);
      wire(t, term(vg, 1), term(gnd, 1));
      wire(t, term(vdd, 2), term(rLoad, 1));
      wire(t, term(rLoad, 2), term(q, 2));
      wire(t, term(q, 3), term(gnd, 1));
      wire(t, term(vg, 2), term(q, 1));
    } else {
      const vg = addSource(t, vddVolts - Math.abs(vgsDrive), -4, 3);
      wire(t, term(vg, 1), term(gnd, 1));
      wire(t, term(vdd, 2), term(q, 3)); // S = +Vdd
      wire(t, term(q, 2), term(rLoad, 1)); // D -> R -> GND
      wire(t, term(rLoad, 2), term(gnd, 1));
      wire(t, term(vg, 2), term(q, 1));
    }
    const sol = solveTopo(t);
    return { t, sol, compId: q, reading: sol.sol.componentReadings.get(q)! };
  };

  // Vgs == Vgs(th) on IRFZ44N (3.0V): weak ~250 uA onset, NOT fully ON!
  const atVth = driveTest('mosfet_n', 'fet_irfz44n', 3.0, 12.0, 10.0).reading;
  assert.ok((atVth.transistorState?.icOrId ?? 1) < 1e-3, `At Vgs=Vth, FET must NOT fully turn on; got Id=${atVth.transistorState?.icOrId}`);

  // Standard IRFZ44N (10V gate) vs Logic IRLZ44N (5V gate) at Vgs = 4.5V driving a 1.5 Ohm load
  const irfzAt4v5 = driveTest('mosfet_n', 'fet_irfz44n', 4.5).reading;
  const irlzAt4v5 = driveTest('mosfet_n', 'fet_irlz44n', 4.5).reading;
  const irfzAt10v = driveTest('mosfet_n', 'fet_irfz44n', 10.0).reading;

  assert.ok(
    (irlzAt4v5.transistorState?.effectiveBetaOrRds ?? 99) < (irfzAt4v5.transistorState?.effectiveBetaOrRds ?? 0) * 0.35,
    `Logic-level IRLZ44N @4.5V (${irlzAt4v5.transistorState?.effectiveBetaOrRds} Ohm) must have <35% Rds(eff) of standard IRFZ44N @4.5V (${irfzAt4v5.transistorState?.effectiveBetaOrRds} Ohm)`
  );
  assert.ok(
    (irfzAt10v.transistorState?.effectiveBetaOrRds ?? 99) < 0.05,
    `IRFZ44N @10V should fully turn on (< 50 mOhm), got ${irfzAt10v.transistorState?.effectiveBetaOrRds}`
  );

  // P-FET: logic-level IRLML6402 @ -4.5V vs standard IRF9540N @ -4.5V
  const irf9540At4v5 = driveTest('mosfet_p', 'fet_irf9540n', 4.5, 12.0, 4.0).reading;
  const irlmlAt4v5 = driveTest('mosfet_p', 'fet_irlml6402', 4.5, 12.0, 4.0).reading;
  assert.ok(
    (irlmlAt4v5.transistorState?.effectiveBetaOrRds ?? 99) < (irf9540At4v5.transistorState?.effectiveBetaOrRds ?? 0) * 0.25,
    `Logic-level IRLML6402 @-4.5V (${irlmlAt4v5.transistorState?.effectiveBetaOrRds}) should far outperform IRF9540N @-4.5V (${irf9540At4v5.transistorState?.effectiveBetaOrRds})`
  );

  // Gate-oxide limit |Vgs| > VgsMax:
  // 18V damages IRLZ44N (VgsMax = ±16V) while IRFZ44N (VgsMax = ±20V) stays safe
  const ovIrlz = driveTest('mosfet_n', 'fet_irlz44n', 18.0, 12.0, 100.0);
  const okIrfz = driveTest('mosfet_n', 'fet_irfz44n', 18.0, 12.0, 100.0);
  assert.equal(ovIrlz.reading.transistorState?.vgsFault, true);
  assert.equal(okIrfz.reading.transistorState?.vgsFault, false);

  const compIrlz = ovIrlz.t.getComponent(ovIrlz.compId)!;
  const defN = ComponentCatalog.byId('mosfet_n')!;
  const varIrlz = getComponentVariant('mosfet_n', compIrlz.variantIndex)!;
  const stressIrlz = computeComponentStressThermal(
    defN.electrical.model,
    compIrlz.params,
    defN.electrical.maxPowerWatts,
    ovIrlz.reading.voltageDrop,
    ovIrlz.reading.currentAmps,
    ovIrlz.reading.powerWatts,
    compIrlz.damage,
    compIrlz.damaged,
    compIrlz.tempC,
    ovIrlz.t.ambientTempC,
    applyVariantThermal(defN.datasheet.thermal, varIrlz),
    varIrlz.ratingOverrides ?? null,
    ovIrlz.reading.transistorState?.vbeOrVgs ?? null
  )!;
  assert.equal(stressIrlz.level, StressLevel.Overloaded);
  advanceComponentDamage(ovIrlz.t, ovIrlz.sol.sol, 5.0);
  assert.ok(compIrlz.damage > 0, 'Gate-oxide overvoltage should accumulate damage');

  // -14V damages IRLML6402 (±12V) while FQP27P06 (±25V) survives
  const ovIrlml = driveTest('mosfet_p', 'fet_irlml6402', 14.0, 16.0, 100.0);
  const okFqp = driveTest('mosfet_p', 'fet_fqp27p06', 14.0, 16.0, 100.0);
  assert.equal(ovIrlml.reading.transistorState?.vgsFault, true);
  assert.equal(okFqp.reading.transistorState?.vgsFault, false);
}

function testMosfetTransientCissCharging(): void {
  // Drive IRFZ44N (Ciss = 1470 pF) through 100 kOhm gate resistor (tau = 147 us) from 10V step
  const idx = variantIndexById('mosfet_n', 'fet_irfz44n')!;
  const t = new TopologyStore();
  const gnd = t.addComponent('ground', { x: 0, y: 6 });
  const vg = addSource(t, 10.0, -4, 3);
  const vdd = addSource(t, 12.0, -4, 0);
  const rg = t.addComponent('resistor', { x: 0, y: 3 });
  t.setComponentParam(rg, 'resistance', 100_000);
  const rd = t.addComponent('resistor', { x: 4, y: 0 });
  t.setComponentParam(rd, 'resistance', 100);
  const q = t.addComponent('mosfet_n', { x: 4, y: 3 }, Rotation.Deg0, 1.0, idx);

  wire(t, term(vg, 1), term(gnd, 1));
  wire(t, term(vdd, 1), term(gnd, 1));
  wire(t, term(vg, 2), term(rg, 1));
  wire(t, term(rg, 2), term(q, 1)); // G
  wire(t, term(vdd, 2), term(rd, 1));
  wire(t, term(rd, 2), term(q, 2)); // D
  wire(t, term(q, 3), term(gnd, 1)); // S

  const nl = compileNetlist(t);
  const ws = new SolverWorkspace();
  const eng = new TransientEngine();

  const sol1 = eng.step(50e-6, t, nl, ws); // ~0.34 tau -> Vgs ~ 2.54 V (still < Vth=3V!)
  const vgs1 = sol1.componentReadings.get(q)!.transistorState!.vbeOrVgs;
  assert.ok(vgs1 > 1.0 && vgs1 < 4.5, `Expected smooth partial Ciss gate charge after 50us, got Vgs=${vgs1}`);

  let vgsNext = vgs1;
  for (let i = 0; i < 15; i++) {
    const s = eng.step(50e-6, t, nl, ws);
    vgsNext = s.componentReadings.get(q)!.transistorState!.vbeOrVgs;
  }
  assert.ok(vgsNext > 9.5 && vgsNext <= 10.01, `Expected Ciss gate voltage to charge toward 10V after ~5 tau, got ${vgsNext}`);
}

// -----------------------------------------------------------------------------
// 3. PHYSICAL, PINOUT, ROTATION & VISUAL TESTS
// -----------------------------------------------------------------------------
function testPinoutsDimensionsRotationAndSprites(): void {
  const bjtNpn = variantsForDef('bjt_npn');
  const bjtPnp = variantsForDef('bjt_pnp');
  const mosN = variantsForDef('mosfet_n');
  const mosP = variantsForDef('mosfet_p');

  assert.equal(bjtNpn.length, 10);
  assert.equal(bjtPnp.length, 10);
  assert.equal(mosN.length, 7);
  assert.equal(mosP.length, 4);

  const checkPinIds = (defId: string, vList: typeof bjtNpn, expectedNames: Record<number, string>) => {
    const def = ComponentCatalog.byId(defId)!;
    assert.ok(def, `Missing catalog def ${defId}`);
    for (let i = 0; i < vList.length; i++) {
      const v = vList[i];
      const t = new TopologyStore();
      const cid = t.addComponent(defId, { x: 10, y: 10 }, Rotation.Deg0, 1.0, i);
      const comp = t.getComponent(cid)!;
      const fp = componentFootprint(def, comp);
      assert.equal(fp.pins.length, 3, `${v.partNumber} must have 3 terminals`);
      for (const pid of [1, 2, 3]) {
        const pin = fp.pins.find((p) => p.id === pid);
        assert.ok(pin, `${v.partNumber} missing electrical pin ID ${pid}`);
        assert.equal(pin.name, expectedNames[pid], `${v.partNumber} pin ${pid} name mismatch`);
      }
      // Rotation preserves electrical IDs & computes distinct valid rotated world positions
      const p0 = componentPinWorldPos(def, comp, 1)!;
      const comp90 = { ...comp, rotation: Rotation.Deg90 };
      const p90 = componentPinWorldPos(def, comp90, 1)!;
      assert.deepEqual(p90, worldPinPosExact(fp, comp.origin, Rotation.Deg90, 1));
      assert.deepEqual(
        componentPinWorldPos(def, { ...comp, rotation: Rotation.Deg180 }, 2),
        worldPinPosExact(fp, comp.origin, Rotation.Deg180, 2)
      );
      assert.deepEqual(
        componentPinWorldPos(def, { ...comp, rotation: Rotation.Deg270 }, 3),
        worldPinPosExact(fp, comp.origin, Rotation.Deg270, 3)
      );
      void p0;
    }
  };

  checkPinIds('bjt_npn', bjtNpn, { 1: 'B', 2: 'C', 3: 'E' });
  checkPinIds('bjt_pnp', bjtPnp, { 1: 'B', 2: 'C', 3: 'E' });
  checkPinIds('mosfet_n', mosN, { 1: 'G', 2: 'D', 3: 'S' });
  checkPinIds('mosfet_p', mosP, { 1: 'G', 2: 'D', 3: 'S' });

  // Specific pinout order verification (left-to-right at Deg0: localPos.x = 0, 1, 2)
  const orderedNames = (defId: string, varId: string) => {
    const def = ComponentCatalog.byId(defId)!;
    const idx = variantIndexById(defId, varId)!;
    const fp = componentFootprint(def, { defId, variantIndex: idx });
    return [...fp.pins].sort((a, b) => a.localPos.x - b.localPos.x).map((p) => p.name).join('-');
  };
  assert.equal(orderedNames('bjt_npn', 'npn_2n3904'), 'E-B-C');
  assert.equal(orderedNames('bjt_npn', 'npn_pn2222a'), 'E-B-C');
  assert.equal(orderedNames('bjt_npn', 'npn_bc547b'), 'C-B-E');
  assert.equal(orderedNames('bjt_npn', 'npn_bc548b'), 'C-B-E');
  assert.equal(orderedNames('bjt_npn', 'npn_bd139'), 'E-C-B');
  assert.equal(orderedNames('bjt_npn', 'npn_tip120'), 'B-C-E');
  assert.equal(orderedNames('bjt_pnp', 'pnp_bc557b'), 'C-B-E');
  assert.equal(orderedNames('bjt_pnp', 'pnp_2n3906'), 'E-B-C');
  assert.equal(orderedNames('bjt_pnp', 'pnp_tip125'), 'B-C-E');
  assert.equal(orderedNames('mosfet_n', 'fet_2n7000'), 'S-G-D');
  assert.equal(orderedNames('mosfet_n', 'fet_bs170'), 'D-G-S');
  assert.equal(orderedNames('mosfet_n', 'fet_irfz44n'), 'G-D-S');
  assert.equal(orderedNames('mosfet_n', 'fet_irlz44n'), 'G-D-S');
  assert.equal(orderedNames('mosfet_p', 'fet_bs250p'), 'D-G-S');
  assert.equal(orderedNames('mosfet_p', 'fet_irf9540n'), 'G-D-S');

  // Breadboard insertion check: 3-pin inline transistor drops cleanly into 3 consecutive breadboard columns
  {
    const t = new TopologyStore();
    const bb = t.addBreadboard(BreadboardKind.Board400, { x: 0, y: 0 });
    const bbInst = t.getBreadboard(bb)!;
    const e5 = bbInst.layout.holes.find((h) => h.label === 'E5')!;
    const idxBc = variantIndexById('bjt_npn', 'npn_bc547b')!;
    const q = t.addComponent('bjt_npn', e5.localPos, Rotation.Deg0, 1.0, idxBc);
    const nl = compileNetlist(t);
    assert.ok(nl.insertedHoleOf({ component: q, pin: 2 }), 'C pin should insert into breadboard hole');
    assert.ok(nl.insertedHoleOf({ component: q, pin: 1 }), 'B pin should insert into breadboard hole');
    assert.ok(nl.insertedHoleOf({ component: q, pin: 3 }), 'E pin should insert into breadboard hole');
    assert.notEqual(nl.netOfPin(q, 1), nl.netOfPin(q, 2), 'B and C must be on distinct breadboard columns');
    assert.notEqual(nl.netOfPin(q, 2), nl.netOfPin(q, 3), 'C and E must be on distinct breadboard columns');
  }

  // Headless Canvas Sprite Smoke Test across all 7 package geometries (to92, to92l, to126, to220, to247, to18, sot23)
  const makeMockCtx = () => {
    const rects: Array<{ w: number; h: number }> = [];
    const texts: string[] = [];
    let arcs = 0;
    const grad = { addColorStop() {} };
    const ctx = {
      fillStyle: '#000',
      strokeStyle: '#000',
      lineWidth: 1,
      lineJoin: 'miter',
      lineCap: 'butt',
      font: '12px sans-serif',
      textAlign: 'left',
      textBaseline: 'alphabetic',
      globalAlpha: 1,
      save() {},
      restore() {},
      translate() {},
      rotate() {},
      scale() {},
      beginPath() {},
      closePath() {},
      moveTo() {},
      lineTo() {},
      rect() {},
      roundRect() {},
      ellipse() {},
      arc() {
        arcs++;
      },
      fill() {},
      stroke() {},
      setLineDash() {},
      fillRect(_x: number, _y: number, w: number, h: number) {
        rects.push({ w, h });
      },
      strokeRect() {},
      fillText(txt: string) {
        texts.push(txt);
      },
      createRadialGradient() {
        return grad;
      },
      createLinearGradient() {
        return grad;
      },
      measureText(txt: string) {
        return { width: txt.length * 6 };
      },
    } as unknown as CanvasRenderingContext2D;
    return { ctx, rects, texts, getArcs: () => arcs };
  };

  const cam = new IsoCamera();
  const vp = { x: 0, y: 0, width: 800, height: 600 };
  const samples: Array<[string, string, string]> = [
    ['bjt_npn', 'npn_bc547b', 'BC547B'], // to92
    ['bjt_npn', 'npn_s8050', 'SS8050'], // to92l
    ['bjt_npn', 'npn_bd139', 'BD139'], // to126
    ['bjt_npn', 'npn_tip120', 'TIP120'], // to220
    ['mosfet_n', 'fet_irfp250', 'IRFP250'], // to247
    ['bjt_npn', 'npn_2n2222a_can', '2N2222A'], // to18
    ['mosfet_p', 'fet_irlml6402', '6402'], // sot23
  ];

  for (const [defId, varId, expectedText] of samples) {
    const t = new TopologyStore();
    const cid = t.addComponent(defId, { x: 4, y: 4 }, Rotation.Deg90, 1.0, variantIndexById(defId, varId)!);
    const comp = t.getComponent(cid)!;
    const mock = makeMockCtx();
    drawComponentSprite(mock.ctx, cam, vp, comp, { selected: true });
    assert.ok(
      mock.texts.some((s) => s.includes(expectedText)),
      `Expected sprite for ${varId} to emit text '${expectedText}', got [${mock.texts.join(', ')}]`
    );
  }
}

// -----------------------------------------------------------------------------
// 4. REGRESSION TESTS (Persistence, Presets, Unmodified Models)
// -----------------------------------------------------------------------------
function testPersistencePresetsAndRegressions(): void {
  // .pxc roundtrip with BJTs + P/N MOSFETs + untouched components
  const t = new TopologyStore();
  const gnd = t.addComponent('ground', { x: 0, y: 6 });
  const tip = t.addComponent('bjt_npn', { x: 4, y: 2 }, Rotation.Deg90, 1.0, variantIndexById('bjt_npn', 'npn_tip120')!);
  const can = t.addComponent('bjt_pnp', { x: 8, y: 2 }, Rotation.Deg180, 1.0, variantIndexById('bjt_pnp', 'pnp_2n2907a_can')!);
  const pmos = t.addComponent('mosfet_p', { x: 12, y: 2 }, Rotation.Deg270, 1.0, variantIndexById('mosfet_p', 'fet_irlml6402')!);
  const reg = t.addComponent('reg_7805', { x: 16, y: 2 });
  t.addWire(term(tip, 3), term(gnd, 1), [], WireColor.Black);

  const raw = serializeTopology(t);
  const loaded = deserializeTopology(raw);
  assert.equal(loaded.components.length, 5);
  assert.equal(getComponentVariant('bjt_npn', loaded.getComponent(tip)!.variantIndex)?.id, 'npn_tip120');
  assert.equal(getComponentVariant('bjt_pnp', loaded.getComponent(can)!.variantIndex)?.id, 'pnp_2n2907a_can');
  assert.equal(getComponentVariant('mosfet_p', loaded.getComponent(pmos)!.variantIndex)?.id, 'fet_irlml6402');
  assert.equal(loaded.getComponent(reg)!.defId, 'reg_7805');

  // Legacy v1 compatibility check (only variant_idx / size_scale, no variant_id)
  const parsed = JSON.parse(raw);
  for (const c of parsed.components) delete c.variant_id;
  const loadedLegacy = deserializeTopology(JSON.stringify(parsed));
  assert.equal(getComponentVariant('bjt_npn', loadedLegacy.getComponent(tip)!.variantIndex)?.id, 'npn_tip120');

  // All 6 built-in presets still build, compile, and converge cleanly via TransientEngine
  for (const preset of CIRCUIT_PRESETS) {
    const pt = preset.build();
    const pnl = compileNetlist(pt);
    const pws = new SolverWorkspace();
    const eng = new TransientEngine();
    const sol = eng.step(1e-3, pt, pnl, pws);
    assert.equal(sol.converged, true, `Preset '${preset.id}' failed to converge`);
  }

  // Verify untouched component definitions are still registered and unchanged in pin count
  assert.equal(ComponentCatalog.byId('resistor')?.footprint.pins.length, 2);
  assert.equal(ComponentCatalog.byId('diode')?.footprint.pins.length, 2);
  assert.equal(ComponentCatalog.byId('reg_7805')?.footprint.pins.length, 3);
  assert.equal(ComponentCatalog.byId('dc_motor')?.footprint.pins.length, 2);
  assert.equal(ComponentCatalog.byId('transformer')?.footprint.pins.length, 4);
}

testBjtNpnVsPnpAndRegions();
testBjtHfeCurrentAndTempDependence();
testBjtDarlingtonVsDiscreteAndRatings();
testMosfetPolarityAndBodyDiode();
testMosfetGateDriveVthAndVgsMax();
testMosfetTransientCissCharging();
testPinoutsDimensionsRotationAndSprites();
testPersistencePresetsAndRegressions();
console.log('ALL TRANSISTOR & MOSFET UPDATE 4 TESTS PASSED');
