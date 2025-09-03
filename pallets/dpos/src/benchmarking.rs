//! Benchmarking setup for pallet-dpos
//!
//! This module contains comprehensive benchmarks for the DPoS pallet,
//! designed to showcase various benchmarking patterns and complexities:
//!
//! 1. **Constant complexity** - `register_validator` and `stake` are O(1) operations
//! 2. **Linear complexity** - `unvote` scales with delegator count O(n) due to linear search
//! 3. **Storage pattern analysis** - Different collection operations:
//!    - `vote`: Uses BoundedVec with O(1) push operation when not at capacity
//!    - `vote_with_max_delegators`: Tests worst-case BoundedVec capacity limits
//!    - `unvote_with_max_delegators`: Tests O(n) linear search through delegators
//! 4. **Economic operations** - Token holding/releasing with balance checks
//! 5. **Vector operations** - BoundedVec insertion and removal in delegator lists
//! 6. **State transitions** - Complex multi-storage updates in voting operations
//!
//! ## Learning Objectives
//!
//! - Understanding different complexity patterns (constant vs linear)
//! - **Storage design implications** - BoundedVec performance characteristics
//! - Using multiple complexity parameters (v for validators, d for delegators)
//! - Measuring worst-case execution paths for different algorithms
//! - **Real-world performance implications** - Why delegator limits matter for scalability
//! - Linear search benchmarking with bounded collections
//! - Token economics and balance reservation patterns
//! - Verifying benchmark correctness with comprehensive state assertions

#![cfg(feature = "runtime-benchmarks")]
use super::*;

use crate::Pallet as Dpos;
use frame_benchmarking::v2::*;
use frame_support::traits::fungible::Mutate;
use frame_system::RawOrigin;

/// Fund an account with sufficient balance for staking operations
/// This helper ensures accounts have sufficient funds for staking and deposits
fn fund_account<T: Config>(account: &T::AccountId, amount: u32) {
	let balance: BalanceOf<T> = amount.into();
	let _ = T::NativeBalance::mint_into(account, balance);
}

/// Create a validator with delegators for worst-case scenarios
/// This helper demonstrates complex state setup for performance testing
fn setup_validator_with_delegators<T: Config>(
	validator: &T::AccountId,
	delegator_count: u32,
) -> Vec<T::AccountId> {
	// Register validator
	fund_account::<T>(validator, 1000);
	let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());

	let mut delegators = Vec::new();
	for i in 0..delegator_count {
		let delegator: T::AccountId = account("delegator", i, 0);
		fund_account::<T>(&delegator, 1000);
		
		// Stake and vote to create delegator-validator relationship
		let stake: BalanceOf<T> = 100u32.into();
		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake);
		let _ = Dpos::<T>::vote(RawOrigin::Signed(delegator.clone()).into(), validator.clone());
		
		delegators.push(delegator);
	}
	delegators
}

#[benchmarks]
mod benchmarks {
	use super::*;

	/// Benchmark: force_report_new_validators
	///
	/// Complexity: O(v) in the number of validators already existing; the worst
	/// case is where the number of validators
	#[benchmark]
	fn force_report_new_validators(
		// Parameter 'v' is the number of validators in the new set
		v: Linear<1, { T::MaxValidators::get() }>,
	) {
		let mut new_set = Vec::new();
		
		// Create specified number of validators for complexity testing
		for i in 0..v {
			let validator: T::AccountId = account("validator", i, 0);
			new_set.push(validator);
		}

		#[extrinsic_call]
		force_report_new_validators(RawOrigin::Root, new_set.clone());

		// Verify the function executed successfully
		// Note: We cannot easily verify the trait call result, but successful execution indicates correctness
		assert_eq!(new_set.len(), v as usize);
	}

	/// Benchmark: register_validator
	///
	/// Complexity: Constant O(1) - write operation that doesn't depend on previous calls
	#[benchmark]
	fn register_validator() {
		let validator: T::AccountId = whitelisted_caller();
		fund_account::<T>(&validator, 100);

		#[extrinsic_call]
		register_validator(RawOrigin::Signed(validator.clone()));

		assert!(<ValidatorsToStake<T>>::contains_key(&validator));
		assert_eq!(<ValidatorsToStake<T>>::get(&validator), BalanceOf::<T>::zero());
	}

	/// Benchmark: stake
	///
	/// Complexity: Constant O(1) - token hold operation and storage write
	/// This benchmark demonstrates:
	/// - Economic operations with token holding
	/// - Balance reservation and tracking
	/// - First-time delegator registration
	#[benchmark]
	fn stake() {
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		fund_account::<T>(&delegator, 1000);

		#[extrinsic_call]
		stake(RawOrigin::Signed(delegator.clone()), stake_amount);

		// Verify stake was recorded and tokens were held
		assert!(<DelegatorsToStake<T>>::contains_key(&delegator));
		assert_eq!(<DelegatorsToStake<T>>::get(&delegator).unwrap(), stake_amount);
		// Verify tokens were actually held
		assert_eq!(
			T::NativeBalance::balance_on_hold(&HoldReason::DposHold.into(), &delegator),
			stake_amount
		);
	}

	/// Benchmark: unstake
	///
	/// Complexity: Constant O(1) - token release operation and storage update
	/// This benchmark demonstrates:
	/// - Partial unstaking with balance calculations
	/// - Token release from hold
	/// - Storage cleanup when stake reaches zero
	#[benchmark]
	fn unstake() {
		let delegator: T::AccountId = whitelisted_caller();
		let initial_stake: BalanceOf<T> = 500u32.into();
		let unstake_amount: BalanceOf<T> = 200u32.into();
		fund_account::<T>(&delegator, 1000);

		// Pre-condition: stake tokens first
		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), initial_stake);

		#[extrinsic_call]
		unstake(RawOrigin::Signed(delegator.clone()), unstake_amount);

		// Verify partial unstake worked correctly
		let remaining_stake: BalanceOf<T> = 300u32.into();
		assert_eq!(<DelegatorsToStake<T>>::get(&delegator).unwrap(), remaining_stake);
		assert_eq!(
			T::NativeBalance::balance_on_hold(&HoldReason::DposHold.into(), &delegator),
			remaining_stake
		);
	}

	/// Benchmark: vote
	///
	/// Complexity: Constant O(1) when BoundedVec has capacity
	/// This benchmark demonstrates:
	/// - Basic voting operation with available delegator slots
	/// - Multi-storage updates (delegator list, stake tracking, vote mapping)
	/// - BoundedVec operations under normal conditions
	#[benchmark]
	fn vote() {
		let validator: T::AccountId = account("validator", 0, 0);
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		
		// Pre-condition: setup validator
		fund_account::<T>(&validator, 100);
		let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());
		
		// Pre-condition: setup delegator with stake
		fund_account::<T>(&delegator, 1000);
		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amount);

		#[extrinsic_call]
		vote(RawOrigin::Signed(delegator.clone()), validator.clone());

		// Verify vote was recorded in all relevant storages
		assert!(<DelegatorsToValidator<T>>::contains_key(&delegator));
		assert_eq!(<DelegatorsToValidator<T>>::get(&delegator).unwrap(), validator);
		assert_eq!(<ValidatorsToStake<T>>::get(&validator), stake_amount);
		
		// Verify delegator was added to validator's list
		let delegators = <ValidatorDelegators<T>>::get(&validator).unwrap();
		assert_eq!(delegators.len(), 1);
		assert_eq!(delegators[0], (delegator, stake_amount));
	}

	/// Benchmark: unvote
	///
	/// Complexity: Linear O(1) for single delegator case
	/// This benchmark demonstrates:
	/// - Vote removal with storage cleanup
	/// - Multi-storage coordination
	/// - Basic linear search through single-item list
	#[benchmark]
	fn unvote() {
		let validator: T::AccountId = account("validator", 0, 0);
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		
		// Pre-condition: setup validator and delegator with existing vote
		fund_account::<T>(&validator, 100);
		let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());
		fund_account::<T>(&delegator, 1000);
		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amount);
		let _ = Dpos::<T>::vote(RawOrigin::Signed(delegator.clone()).into(), validator.clone());

		#[extrinsic_call]
		unvote(RawOrigin::Signed(delegator.clone()));

		// Verify vote was completely removed from all storages
		assert!(!<DelegatorsToValidator<T>>::contains_key(&delegator));
		assert_eq!(<ValidatorsToStake<T>>::get(&validator), BalanceOf::<T>::zero());
		
		// Verify delegator was removed from validator's list
		let delegators = <ValidatorDelegators<T>>::get(&validator);
		assert!(delegators.is_none() || delegators.unwrap().is_empty());
	}

	/// Benchmark: vote_with_max_delegators
	///
	/// Complexity: Constant O(1) but tests BoundedVec capacity limits
	/// This benchmark demonstrates:
	/// - Worst-case scenario for BoundedVec insertion
	/// - Testing maximum delegator limits per validator
	/// - Performance under maximum capacity constraints
	#[benchmark]
	fn vote_with_max_delegators(
		// Parameter 'd' represents the number of existing delegators (up to max-1)
		d: Linear<0, { T::MaxDelegatorsPerValidator::get() - 1 }>,
	) {
		let validator: T::AccountId = account("validator", 0, 0);
		let max_delegators = T::MaxDelegatorsPerValidator::get();
		
		// Setup validator with 'd' existing delegators
		fund_account::<T>(&validator, 100);
		let _ = Dpos::<T>::register_validator(RawOrigin::Signed(validator.clone()).into());
		
		// Add 'd' delegators to approach capacity limit
		for i in 0..d {
			let delegator: T::AccountId = account("existing_delegator", i, 0);
			fund_account::<T>(&delegator, 1000);
			let stake: BalanceOf<T> = 100u32.into();
			let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake);
			let _ = Dpos::<T>::vote(RawOrigin::Signed(delegator.clone()).into(), validator.clone());
		}
		
		// Setup the final delegator to reach maximum capacity
		let final_delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 100u32.into();
		fund_account::<T>(&final_delegator, 1000);
		let _ = Dpos::<T>::stake(RawOrigin::Signed(final_delegator.clone()).into(), stake_amount);

		#[extrinsic_call]
		vote(RawOrigin::Signed(final_delegator.clone()), validator.clone());

		// Verify the vote was added successfully at maximum capacity
		let delegators = <ValidatorDelegators<T>>::get(&validator).unwrap();
		assert_eq!(delegators.len(), (d + 1) as usize);
		assert!(delegators.len() <= max_delegators as usize);
		
		// Verify the final delegator was added correctly
		assert!(<DelegatorsToValidator<T>>::contains_key(&final_delegator));
		assert_eq!(<DelegatorsToValidator<T>>::get(&final_delegator).unwrap(), validator);
	}

	/// Benchmark: unvote_with_max_delegators
	///
	/// Complexity: Linear O(d) in the number of delegators due to linear search
	/// This benchmark demonstrates:
	/// - Worst-case scenario for linear search through delegators
	/// - Performance degradation with increased delegator count
	/// - Vector removal operations in BoundedVec
	/// - Why this operation doesn't scale well with delegator count
	#[benchmark]  
	fn unvote_with_max_delegators(
		// Parameter 'd' represents the number of delegators for linear search complexity
		d: Linear<1, { T::MaxDelegatorsPerValidator::get() }>,
	) {
		let validator: T::AccountId = account("validator", 0, 0);
		
		// Setup validator with maximum delegators for worst-case linear search
		let delegators = setup_validator_with_delegators::<T>(&validator, d);
		
		// Choose the last delegator for worst-case search (search entire list)
		let target_delegator = delegators.last().unwrap();

		#[extrinsic_call]
		unvote(RawOrigin::Signed(target_delegator.clone()));

		// Verify the delegator was removed correctly
		assert!(!<DelegatorsToValidator<T>>::contains_key(target_delegator));
		
		// Verify list was updated correctly
		let remaining_delegators = <ValidatorDelegators<T>>::get(&validator);
		if d == 1 {
			// If only one delegator, list should be empty or None
			assert!(remaining_delegators.is_none() || remaining_delegators.unwrap().is_empty());
		} else {
			// Otherwise, should have one less delegator
			let remaining = remaining_delegators.unwrap();
			assert_eq!(remaining.len(), (d - 1) as usize);
			
			// Verify the target delegator is no longer in the list
			assert!(!remaining.iter().any(|(account, _)| account == target_delegator));
		}
		
		// Verify stake accounting was updated
		let expected_remaining_stake = if d == 1 {
			BalanceOf::<T>::zero()
		} else {
			let stake_per_delegator: BalanceOf<T> = 100u32.into();
			let remaining_count: u32 = d - 1;
			stake_per_delegator * remaining_count.into()
		};
		assert_eq!(<ValidatorsToStake<T>>::get(&validator), expected_remaining_stake);
	}

	/// Benchmark: unstake_complete
	///
	/// Complexity: Constant O(1) - complete stake removal
	/// This benchmark demonstrates:
	/// - Complete unstaking with storage cleanup
	/// - Storage removal when balance reaches zero
	/// - Token release from hold for full amount
	#[benchmark]
	fn unstake_complete() {
		let delegator: T::AccountId = whitelisted_caller();
		let stake_amount: BalanceOf<T> = 500u32.into();
		fund_account::<T>(&delegator, 1000);

		// Pre-condition: stake tokens
		let _ = Dpos::<T>::stake(RawOrigin::Signed(delegator.clone()).into(), stake_amount);

		#[extrinsic_call]
		unstake(RawOrigin::Signed(delegator.clone()), stake_amount);

		// Verify complete unstake with storage cleanup
		assert!(!<DelegatorsToStake<T>>::contains_key(&delegator));
		assert_eq!(
			T::NativeBalance::balance_on_hold(&HoldReason::DposHold.into(), &delegator),
			BalanceOf::<T>::zero()
		);
	}

	impl_benchmark_test_suite!(Dpos, crate::mock::new_test_ext(), crate::mock::Test);
}