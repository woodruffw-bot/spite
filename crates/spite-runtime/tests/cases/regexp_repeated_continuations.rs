//! Fixed sequels participate in repeated-group endpoint selection.

use spite_runtime::{Error, Limits, Realm, Value};

use crate::common::assert_true;

#[test]
fn greedy_lazy_and_bounded_groups_shorten_before_matching_fixed_sequels() {
    assert_true(
        r#"
            let a = /(ab)+(ab)/d.exec('ababab'),
                b = /(ab)+?(ab)/d.exec('ababab');
            a[0] === 'ababab' && a.indices[1][0] === 2 && a.indices[2][0] === 4 && b[0] === 'abab' && b
                .indices[1][0] === 0 && b.indices[2][0] === 2
        "#,
    );
    assert_true(
        r#"
            let a = /([ab][ab]){1,2}([ab]b)/d.exec('aaaaab'),
                b = /([ab][ab]){1,2}?([ab]b)/d.exec('aaaaab'),
                c = /([ab][ab]){0,1}([ab]b)/d.exec('aaaaab');
            a.index === 0 && a[0] === 'aaaaab' && a.indices[1][0] === 2 && a.indices[2][0] === 4 && b[
                0] === 'aaaaab' && c.index === 2 && c[0] === 'aaab'
        "#,
    );
    assert_true(
        r#"
            let a = /(ab)*?(ab)/d.exec('abab'),
                b = /(ab)*(ab)/d.exec('abab');
            a[0] === 'ab' && a[1] === undefined && a[2] === 'ab' && b[0] === 'abab' && b[1] === 'ab' && b
                .indices[2][0] === 2
        "#,
    );
}

#[test]
fn iteration_empty_and_fixed_sequel_captures_remain_distinct() {
    assert_true(
        r#"
            let a = /(([ab])([ab])()){2}([ab]b)()/d.exec('aaaaab');
            a.length === 7 && a[1] === 'aa' && a[2] === 'a' && a[3] === 'a' && a[4] === '' && a[5] ===
                'ab' && a[6] === '' && a.indices[1][0] === 2 && a.indices[4][0] === 4 && a.indices[5][
                    0
                ] === 4 && a.indices[6][0] === 6
        "#,
    );
    assert_true(
        r#"
            let a = /(ab){0}(a)()/d.exec('a');
            a[1] === undefined && a[2] === 'a' && a[3] === '' && a.indices[1] === undefined && a.indices[2]
                [0] === 0 && a.indices[3][0] === 1 && Object.hasOwn(a, '1') && Object.hasOwn(a.indices,
                    '1')
        "#,
    );
}

#[test]
fn outer_and_internal_assertions_filter_sequel_positions_with_explicit_multiline() {
    assert_true(
        r#"
            let a = /^((^a$\n){2}(a))$/dm.exec('x\na\na\na\n');
            a.index === 2 && a[1] === 'a\na\na' && a.indices[2][0] === 4 && a.indices[3][0] === 6 &&
                /^((^a$\n){2}(a))$/.exec('a\na\na') === null
        "#,
    );
    assert_true(
        r#"
            let a = /(a())+($)(\n)/dm.exec('aaa\n');
            a[0] === 'aaa\n' && a[1] === 'a' && a[2] === '' && a[3] === '' && a[4] === '\n' && a.indices[1]
                [0] === 2 && a.indices[2][0] === 3 && a.indices[3][0] === 3 && a.indices[4][0] === 3
        "#,
    );
    assert_true(
        r#"
            let a = /(^){2}(a)/dm.exec('x\na'),
                b = /(\b\B)*(a)/d.exec('a');
            a.index === 2 && a[1] === '' && a[2] === 'a' && b[1] === undefined && b[2] === 'a' &&
                /(\b\B)+(a)/.exec('a') === null && /\b((ab)+(ab))\b/.exec('abab')[1] === 'abab'
        "#,
    );
}

#[test]
fn enclosing_alternative_slots_and_source_order_use_the_complete_match() {
    assert_true(
        r#"
            let a = /((ab)+(ab))|(b+)/d.exec('ababab');
            a[1] === 'ababab' && a[2] === 'ab' && a[3] === 'ab' && a[4] === undefined && a.indices[2][
                0] === 2 && a.indices[3][0] === 4
        "#,
    );
    assert_true(
        r#"
            let a = /(ab)+a|(ab)+ab/d.exec('ababab');
            a.index === 0 && a[0] === 'ababa' && a[1] === 'ab' && a[2] === undefined && a.indices[1][0] ===
                2
        "#,
    );
    assert_true(
        r#"
            let a = /^((ab)+(ab))$/d.exec('ababab');
            a[1] === 'ababab' && a[2] === 'ab' && a[3] === 'ab' && a.indices[1][1] === 6 && a.indices[2][
                0] === 2 && a.indices[3][0] === 4 && /^(ab)+ab$/.exec('ababa') === null
        "#,
    );
}

#[test]
fn global_sticky_dotall_case_and_surrogates_keep_actual_utf16_sequel_offsets() {
    assert_true(
        r#"
            let r = /(ab)+(ab)/dg,
                a = r.exec('abab xababab'),
                b = r.exec('abab xababab');
            a.index === 0 && a.indices[2][0] === 2 && b.index === 6 && b.indices[1][0] === 8 && b.indices[
                    2][0] === 10 && r.lastIndex === 12 && r.exec('abab xababab') === null && r
                .lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /(ab)+(ab)/dy;
            r.lastIndex = 1;
            let a = r.exec('xababab'),
                ok = a.index === 1 && a.indices[1][0] === 3 && a.indices[2][0] === 5 && r.lastIndex === 7;
            ok && r.exec('xababab') === null && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let a = /([µ][µ])+(x)/di.exec('Μµx'),
                b = /(.a)+([ab])/ds.exec('\na\nab'),
                c = /(\uD83D\uDCA9)+(\uDCA9)/d.exec('💩💩\uDCA9');
            a[1] === 'Μµ' && a.indices[2][0] === 2 && b[1] === '\na' && b.indices[2][0] === 4 &&
                /(.a)+([ab])/.exec('\na\nab') === null && c[1] === '💩' && c.indices[1][0] === 2 && c
                .indices[2][0] === 4
        "#,
    );
}

#[test]
fn generic_consumers_callbacks_and_intrinsic_results_keep_iteration_and_sequel_slots() {
    assert_true(
        r#"
            'ababab'.replace(/(ab)+(ab)/, '<$1,$2>') === '<ab,ab>'
                && 'xabababy'.split(/(ab)+(ab)/).join(',') === 'x,ab,ab,y'
                && 'xababab'.search(/(ab)+(ab)/) === 1;
        "#,
    );
    assert_true(
        r#"
            let seen;
            let s = 'xababab'.replace(/(ab)+(ab)/, (whole, last, sequel, index, input) => {
                seen = [whole, last, sequel, index, input];
                return 'q'
            });
            s === 'xq' && seen[0] === 'ababab' && seen[1] === 'ab' && seen[2] === 'ab' && seen[3] === 1 &&
                seen[4] === 'xababab'
        "#,
    );
    assert_true(
        r#"
            let r = /(ab)+(ab)$/dgm,
                a = [...'abab\nabababab'.matchAll(r)];
            a.length === 2 && a[0].indices[2][0] === 2 && a[1].indices[1][0] === 9 && a[1].indices[2][
                0
            ] === 11 && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let calls = 0;
            Object.defineProperty(Array.prototype, '1', {
                set() {
                    calls++
                },
                configurable: true
            });
            let a = /(ab){0}(a)()/d.exec('a');
            calls === 0 && a[1] === undefined && a[2] === 'a' && a[3] === '' && Object.hasOwn(a.indices,
                '1') && a.indices[1] === undefined
        "#,
    );
}

#[test]
fn work_limits_and_composition_results() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(100000),
        ..Limits::default()
    });
    realm
        .eval("let r=/(ab)+(c)/y,s='ab'.repeat(10000)+'c',flag=0")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(s)}catch{flag=1}finally{flag=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("flag===0&&r.lastIndex===0"),
        Ok(Value::Boolean(true))
    );
    for source in [
        r"/(?:(?:x(ab|a)+c)|){2,3}/.test('xababc')",
        r"/(?:(?:(ab|a)+c)|){2,3}/.test('abc')",
        r"/(?:(?:(?:(?:(ab)+(a)+){2}){2})|){2,3}/.test('aba')",
        r"/(?:(?:(?:(?:(ab)+a+){2}){2})|){2,3}/.test('aba')",
        r"/(?:(?:(?:(?<n>ab)+c\k<n>){2})|){2,3}/.test('abc')",
        r"/(?:(?:(?:(ab)+\1){2})|){2,3}/.test('abab')",
        r"/(ab)+c/u.test('abc')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}
