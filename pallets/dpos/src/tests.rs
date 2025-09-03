use std::hint::assert_unchecked;
use std::ops::Index;
use crate::mock::AccountId;
use crate::{mock::*, *};
use frame_support::{assert_err, assert_ok};
use frame_support::traits::fungible::{Inspect, InspectHold, Mutate};
use log::{info, error};
use sp_io::logging;
use crate::mock::{Balance, Balances};

// Test for adding validator
// Test for adding delegate
// 			releaseing stake
// Test for validator voting for delegate
// Test for checking rewards after it (what do rewards look like?)

// Test for whole flow

#[test]
fn add_validator() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		for i in 0..MaxValidators::get() {
			assert_ok!(Dpos::register_validator(RuntimeOrigin::signed(
				i as AccountId
			)));
		}
	});
}

#[test]
fn stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_err!(Dpos::stake(origin.clone(), 0), Error::<Test>::NoStakeSpecified);

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert!(Dpos::stake(origin.clone(), 10).is_err());
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);

		info!("{}", Balances::reserved_balance(&account_id));
		info!("{:?}", Balances::locks(&account_id));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_ok!(Dpos::stake(origin.clone(), 10));

		assert!(<DelegatorsRegistered<Test>>::contains_key(&account_id));
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 10);
	});
}

fn instantiate_test_account(account_id: AccountId) -> RuntimeOrigin {
	Balances::mint_into(&account_id, 1).expect("minting min balance failed");
	RuntimeOrigin::signed(account_id)
}

fn instantiate_test_account_with_funds(account_id: AccountId, funds: Balance) -> RuntimeOrigin{
	let adjusted_balance = funds + 1;
	Balances::mint_into(&account_id, adjusted_balance).expect("minting min balance failed");
	RuntimeOrigin::signed(account_id)
}

#[test]
fn release_stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_ok!(Dpos::stake(origin.clone(), 5));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 5);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 5);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 3);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 3);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 1);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id).unwrap(), 1);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);
		assert_eq!(<DelegatorsRegistered<Test>>::get(&account_id), None);

		assert!(!<DelegatorsRegistered<Test>>::contains_key(&account_id)); // TODO it should be removed
	});
}

// TODO prevent stake of 0
#[test]
fn vote_count() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);

		for i in 1..5 {
			let delegator = instantiate_test_account_with_funds(i as AccountId, i * 10);
			assert_ok!(Dpos::stake(delegator, i * 10));
		}

		let validator_1_id = 10 as AccountId;
		let validator_1 = instantiate_test_account(validator_1_id);
		assert_ok!(Dpos::register_validator(validator_1));

		let validator_2_id = 11 as AccountId;
		let validator_2 = instantiate_test_account(validator_2_id);
		assert_ok!(Dpos::register_validator(validator_2));

		let invalid_address = 12 as AccountId;
		// not a real validator
		assert!(Dpos::vote(RuntimeOrigin::signed(0 as AccountId), invalid_address).is_err());
		// not a real delegator
		assert!(Dpos::vote(RuntimeOrigin::signed(invalid_address), validator_1_id).is_err());

		for i in 1..3 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_1_id));
		}

		for i in 3..5 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_2_id));
		}

		let delegators = <ValidatorDelegators<Test>>::get(validator_1_id).unwrap();
		for i in 1..3 {
			assert!(delegators.contains(&(i as AccountId, i * 10)));
		}

		let delegators = <ValidatorDelegators<Test>>::get(validator_2_id).unwrap();
		for i in 3..5 {
			assert!(delegators.contains(&(i as AccountId, i * 10)));
		}

		let balance1 = <ValidatorsToStake<Test>>::get(validator_1_id);
		assert_eq!(balance1, 30);
		let balance2 = <ValidatorsToStake<Test>>::get(validator_2_id);
		assert_eq!(balance2, 70);

		let best_validator = Dpos::get_top_n_validators(1);
		assert_eq!(best_validator.len(), 1);
		assert_eq!(*Dpos::get_top_n_validators(1).index(0), validator_2_id);
	})
}

#[test]
fn vote_errors() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		let delegator = instantiate_test_account_with_funds(200 as AccountId, 10);
		assert_ok!(Dpos::stake(delegator, 10));

		for i in 1..4 {
			let delegator = instantiate_test_account_with_funds(i as AccountId, i * 10);
			assert_ok!(Dpos::stake(delegator, i * 10));
		}

		let validator_id = 10 as AccountId;
		let validator = instantiate_test_account(validator_id);
		assert_ok!(Dpos::register_validator(validator));

		for i in 1..3 {
			let delegator = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator, validator_id));
		}

		let delegator = RuntimeOrigin::signed(3 as AccountId);
		assert!(Dpos::vote(delegator, validator_id).is_err());
	})
}

#[test]
fn rewards() {
	new_test_ext().execute_with(|| {
		System::set_block_number(2);

		assert_eq!(Balances::balance(&10), 0); // 10
		assert_eq!(Balances::balance(&0), 0); // (1/3) * 20
		assert_eq!(Balances::balance(&1), 0); // (2/3) * 20

		let delegator_1 = instantiate_test_account_with_funds(0 as AccountId, 10);
		assert_ok!(Dpos::stake(delegator_1.clone(), 10));
		assert!(<DelegatorsRegistered<Test>>::get(0 as AccountId).is_some());

		let delegator_2 = instantiate_test_account_with_funds(1 as AccountId, 20);
		assert_ok!(Dpos::stake(delegator_2, 20));
		assert!(<DelegatorsRegistered<Test>>::get(1 as AccountId).is_some());

		let b10 = Balances::balance(&1);
		let b1 = Balances::reserved_balance(&1);
		let b20 = Balances::balance(&2);
		let b2 = Balances::reserved_balance(&2);

		let validator_1_id = 10 as AccountId;
		let validator_1 = instantiate_test_account(validator_1_id);
		assert_ok!(Dpos::register_validator(validator_1));

		let validator_2_id = 11 as AccountId;
		let validator_2 = instantiate_test_account(validator_2_id);
		assert_ok!(Dpos::register_validator(validator_2));

		for i in 0..2 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_1_id));
		}

		let b110 = Balances::balance(&0);
		let b11 = Balances::reserved_balance(&0);
		let b120 = Balances::balance(&1);
		let b12 = Balances::reserved_balance(&1);
		// nothing updated yet; era has not completed
		next_block();
		assert_eq!(Balances::balance(&10), 1); // 10
		assert_eq!(Balances::balance(&0), 1); // (1/3) * 20
		assert_eq!(Balances::balance(&1), 1); // (2/3) * 20

		assert_ok!(Dpos::unvote(delegator_1.clone()));
		assert_ok!(Dpos::vote(delegator_1, validator_2_id));

		next_block();


		let b101 = Balances::balance(&0);
		let b11 = Balances::reserved_balance(&0);
		let b201 = Balances::balance(&1);
		let b21 = Balances::reserved_balance(&1);

		assert_eq!(Balances::balance(&10), 20);
		assert_eq!(Balances::balance(&0), ((1/3) * 20) + 20); // all of second block rewards went to validator 2, whose only delegator was delegator_1
		assert_eq!(Balances::balance(&1), (2/3) * 20);
	})
}
