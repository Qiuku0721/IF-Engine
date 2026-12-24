//! First executable rules-v1 arithmetic contracts. Values remain balance candidates.
use crate::allocate;
use game_content::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Scale {
    pub coordination_bp: u16,
    pub deploy_hours: u16,
    pub recovery_points: u16,
    pub muster_hours: u16,
}
pub fn scale(establishment: u64) -> Result<Scale> {
    Ok(match establishment {
        0 => return Err("empty establishment".into()),
        1..=3999 => Scale {
            coordination_bp: 10000,
            deploy_hours: 2,
            recovery_points: 8,
            muster_hours: 2,
        },
        4000..=9999 => Scale {
            coordination_bp: 9500,
            deploy_hours: 4,
            recovery_points: 7,
            muster_hours: 4,
        },
        _ => Scale {
            coordination_bp: 9000,
            deploy_hours: 6,
            recovery_points: 6,
            muster_hours: 6,
        },
    })
}

/// Each transfer sees only stage-opening weights. Incoming weight cannot fund outgoing requests.
pub fn transfer_support(weights: &[u64], requests: &[(usize, usize, u64)]) -> Result<Vec<u64>> {
    if weights.iter().map(|&x| u128::from(x)).sum::<u128>() != 1000000 {
        return Err("support must sum to one million".into());
    }
    let mut out = weights.to_vec();
    for &(from, to, _) in requests {
        if from >= weights.len() || to >= weights.len() || from == to {
            return Err("invalid support transfer".into());
        }
    }
    for (donor, &available) in weights.iter().enumerate() {
        let group: Vec<_> = requests
            .iter()
            .filter(|&&(from, _, _)| from == donor)
            .collect();
        let q: Vec<_> = group.iter().map(|&&(_, _, n)| n).collect();
        for (&(_, to, _), n) in group.into_iter().zip(allocate(available, &q)?) {
            out[donor] -= n;
            out[to] = out[to].checked_add(n).ok_or("support overflow")?;
        }
    }
    Ok(out)
}

#[derive(Debug, PartialEq, Eq)]
pub struct BattleDamage {
    pub hit: u64,
    pub casualties: u64,
    pub dead: u64,
    pub wounded: u64,
    pub organization_loss_bp: u64,
}
pub fn damage(fire: u64, defense: u64, jitter_bp: u16, committed: u64) -> Result<BattleDamage> {
    if committed == 0 || !(9000..=11000).contains(&jitter_bp) {
        return Err("invalid battle input".into());
    }
    let base = u128::from(fire) * 100 / (100 + u128::from(defense));
    let hit = u64::try_from(base * u128::from(jitter_bp) / 10000).map_err(|_| "damage overflow")?;
    let casualties = (hit / 10).min(committed);
    let dead = (u128::from(casualties) * 30 / 100) as u64;
    let org = (u128::from(hit) * 10000 / u128::from(committed)).min(3000) as u64;
    Ok(BattleDamage {
        hit,
        casualties,
        dead,
        wounded: casualties - dead,
        organization_loss_bp: org,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn support_transfers() {
        assert_eq!(
            transfer_support(&[600000, 300000, 100000], &[(0, 1, 20000)]).unwrap(),
            vec![580000, 320000, 100000]
        );
        assert_eq!(
            transfer_support(&[600000, 300000, 100000], &[(0, 1, 400000), (0, 2, 400000)]).unwrap(),
            vec![0, 600000, 400000]
        );
        assert_eq!(
            transfer_support(&[600000, 300000, 100000], &[(0, 1, 600000), (1, 2, 600000)]).unwrap(),
            vec![0, 600000, 400000]
        );
    }
    #[test]
    fn scale_uses_establishment() {
        assert_eq!(scale(3999).unwrap().coordination_bp, 10000);
        assert_eq!(scale(4000).unwrap().coordination_bp, 9500);
        assert_eq!(scale(10000).unwrap().coordination_bp, 9000);
        assert!(scale(0).is_err());
    }
    #[test]
    fn simultaneous_damage_example() {
        assert_eq!(
            damage(120, 100, 10000, 1000).unwrap(),
            BattleDamage {
                hit: 60,
                casualties: 6,
                dead: 1,
                wounded: 5,
                organization_loss_bp: 600
            }
        );
        assert!(damage(120, 100, 0, 1000).is_err());
    }
}
